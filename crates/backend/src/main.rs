use axum::{
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use hoondee_shared::{
    parse_thai_meal_description, recommend_next_meals_filtered, reconcile_food_item_macros,
    AiAnalysisRequest, AiAnalysisResponse, AiMealSuggestRequest, AiMealSuggestResponse,
    AnalyzedFoodItem, NextMealSuggestion, PublicRuntimeConfig,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{env, net::SocketAddr, path::PathBuf, sync::Arc};
use tower_http::{
    cors::{Any, CorsLayer},
    services::{ServeDir, ServeFile},
};

const DEFAULT_SUPABASE_URL: &str = "https://trjuctnskzxyxirfwnbm.supabase.co";
const DEFAULT_SUPABASE_ANON_KEY: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJzdXBhYmFzZSIsInJlZiI6InRyanVjdG5za3p4eXhpcmZ3bmJtIiwicm9sZSI6ImFub24iLCJpYXQiOjE3OTc0Mjg0MjgsImV4cCI6MjExMzAwNDQyOH0.QgTtgNSmvpXC6BKUWieUeNrt4ZDuGKFZANprc5511dA";

#[derive(Clone)]
struct ServerState {
    http_client: reqwest::Client,
    supabase_url: String,
    supabase_anon_key: String,
    gemini_api_key: Option<String>,
    gemini_model: String,
}

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();

    let supabase_url = env::var("SUPABASE_URL")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_SUPABASE_URL.to_string());

    let supabase_anon_key = env::var("SUPABASE_ANON_KEY")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_SUPABASE_ANON_KEY.to_string());

    let gemini_api_key = env::var("GEMINI_API_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let gemini_model = env::var("GEMINI_MODEL")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "gemini-3.1-flash-lite".to_string());

    let port: u16 = env::var("PORT")
        .ok()
        .and_then(|p| p.trim().parse().ok())
        .unwrap_or(10000);

    let state = Arc::new(ServerState {
        http_client: reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(25))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new()),
        supabase_url,
        supabase_anon_key,
        gemini_api_key,
        gemini_model,
    });

    let dist_dir = resolve_dist_dir();
    let index_file = dist_dir.join("index.html");

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let api_routes = Router::new()
        .route("/health", get(health_handler))
        .route("/config", get(config_handler))
        .route(
            "/analyze",
            post(analyze_handler).layer(DefaultBodyLimit::max(8 * 1024 * 1024)),
        )
        .route("/suggest-meals", post(suggest_meals_handler))
        .with_state(state);

    let static_service = ServeDir::new(&dist_dir).not_found_service(ServeFile::new(index_file));

    let app = Router::new()
        .nest("/api", api_routes)
        .fallback_service(static_service)
        .layer(cors);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    println!(
        "🌿 เซิร์ฟเวอร์ 'หุ่นดี' (Pure Rust Axum) พร้อมให้บริการที่ http://0.0.0.0:{}",
        port
    );
    println!("📁 เสิร์ฟไฟล์หน้าเว็บ WASM จาก: {}", dist_dir.display());
    let _ = std::io::Write::flush(&mut std::io::stdout());

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("ไม่สามารถเปิดพอร์ตเซิร์ฟเวอร์ได้");

    axum::serve(listener, app)
        .await
        .expect("เซิร์ฟเวอร์หยุดทำงานโดยไม่คาดคิด");
}

fn resolve_dist_dir() -> PathBuf {
    let candidates = [
        PathBuf::from("crates/frontend/dist"),
        PathBuf::from("dist"),
        PathBuf::from("../frontend/dist"),
    ];
    for c in candidates {
        if c.exists() {
            return c;
        }
    }
    PathBuf::from("crates/frontend/dist")
}

async fn health_handler() -> impl IntoResponse {
    Json(json!({
        "status": "ok",
        "app": "หุ่นดี",
        "language": "Rust 100%",
    }))
}

async fn config_handler(State(state): State<Arc<ServerState>>) -> impl IntoResponse {
    Json(PublicRuntimeConfig {
        supabase_url: state.supabase_url.clone(),
        supabase_anon_key: state.supabase_anon_key.clone(),
        gemini_cloud_configured: state.gemini_api_key.is_some(),
        gemini_model: state.gemini_model.clone(),
    })
}

fn resolve_active_gemini_key(state: &ServerState, headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-gemini-api-key")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| state.gemini_api_key.clone())
}

#[derive(Debug, Deserialize)]
struct GeminiRawOutput {
    meal_title: Option<String>,
    items: Option<Vec<GeminiRawItem>>,
    dietitian_tip: Option<String>,
    confidence_pct: Option<u8>,
}

#[derive(Debug, Deserialize)]
struct GeminiRawItem {
    name: Option<String>,
    portion_unit: Option<String>,
    portion_amount: Option<f64>,
    calories: Option<i32>,
    protein_g: Option<f64>,
    carbs_g: Option<f64>,
    fat_g: Option<f64>,
    sodium_mg: Option<i32>,
    sugar_g: Option<f64>,
}

async fn analyze_handler(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Json(req): Json<AiAnalysisRequest>,
) -> impl IntoResponse {
    if let Some(api_key) = resolve_active_gemini_key(&state, &headers) {
        match call_gemini_vision(&state.http_client, &api_key, &state.gemini_model, &req).await {
            Ok(resp) => return (StatusCode::OK, Json(resp)).into_response(),
            Err(err_msg) => {
                eprintln!("Gemini Cloud API warning: {}", err_msg);
                let mut fallback = fallback_analysis(&req);
                fallback.engine_used = format!("ระบบสำรองในเครื่อง ({})", err_msg);
                return (StatusCode::OK, Json(fallback)).into_response();
            }
        }
    }

    let fallback = fallback_analysis(&req);
    (StatusCode::OK, Json(fallback)).into_response()
}

#[derive(Debug, Deserialize)]
struct GeminiSuggestWrapper {
    suggestions: Option<Vec<GeminiRawSuggestion>>,
}

#[derive(Debug, Deserialize)]
struct GeminiRawSuggestion {
    title: Option<String>,
    portion_label: Option<String>,
    calories: Option<i32>,
    protein_g: Option<f64>,
    carbs_g: Option<f64>,
    fat_g: Option<f64>,
    sodium_mg: Option<i32>,
    sugar_g: Option<f64>,
    where_to_find_th: Option<String>,
    reason_th: Option<String>,
}

/// ฟีเจอร์ใหม่: ให้ Gemini คิดเมนูอาหารควบคุมน้ำหนักพร้อมสถานที่ซื้อจริงในไทย ตามโควตาแคลอรี่/คาร์บ/โปรตีนที่เหลือและความต้องการผู้ใช้
async fn suggest_meals_handler(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Json(req): Json<AiMealSuggestRequest>,
) -> impl IntoResponse {
    if let Some(api_key) = resolve_active_gemini_key(&state, &headers) {
        match call_gemini_meal_ideator(&state.http_client, &api_key, &state.gemini_model, &req)
            .await
        {
            Ok(resp) => return (StatusCode::OK, Json(resp)).into_response(),
            Err(err_msg) => {
                eprintln!("Gemini Suggest Meals warning: {}", err_msg);
            }
        }
    }

    let combined_kw = format!("{} {}", req.venue_filter_th, req.preference_th);
    let fallback_list = recommend_next_meals_filtered(
        req.remaining_kcal,
        req.remaining_protein_g,
        req.current_sodium_mg,
        req.sodium_limit_mg,
        &combined_kw,
    );
    (
        StatusCode::OK,
        Json(AiMealSuggestResponse {
            suggestions: fallback_list,
            engine_used: "คลังเมนูควบคุมน้ำหนักนักกำหนดอาหารไทย".to_string(),
        }),
    )
        .into_response()
}

async fn call_gemini_meal_ideator(
    client: &reqwest::Client,
    api_key: &str,
    model: &str,
    req: &AiMealSuggestRequest,
) -> Result<AiMealSuggestResponse, String> {
    let venue_note = if req.venue_filter_th.trim().is_empty() {
        "ร้านที่หาซื้อง่ายในไทยทั่วไป (เช่น 7-Eleven, ร้านอาหารตามสั่ง, ร้านก๋วยเตี๋ยว, ตลาดนัด, ซูเปอร์มาร์เก็ต/ฟู้ดคอร์ทในห้าง)"
    } else {
        req.venue_filter_th.trim()
    };

    let pref_note = if req.preference_th.trim().is_empty() {
        "เน้นอิ่มนาน โปรตีนถึงเป้า รสชาติอร่อยทานง่ายไม่จำเจ"
    } else {
        req.preference_th.trim()
    };

    let budget_cal = req.remaining_kcal.clamp(160, 1200);
    let sod_left = (req.sodium_limit_mg - req.current_sodium_mg).max(250);

    let prompt = format!(
        "คุณคือนักกำหนดอาหารวิชาชีพในประเทศไทย จงคิด 'เมนูอาหารควบคุมน้ำหนัก 3 เมนู' ที่หาซื้อได้จริงในชีวิตประจำวัน พร้อมระบุ 'สถานที่ขาย/พิกัดซื้อ' อย่างชัดเจน\n\
        เงื่อนไขโภชนาการของผู้ใช้ตอนนี้:\n\
        - งบพลังงานมื้อนี้: ประมาณ {cal} แคลอรี่ (ห้ามเกิน {max_cal} แคลอรี่)\n\
        - โปรตีนที่ยังต้องการเพิ่ม: {pro:.0} กรัม, คาร์โบไฮเดรตคงเหลือ: {carb:.0} กรัม, ไขมันคงเหลือ: {fat:.0} กรัม\n\
        - โซเดียมที่เหลือได้วันนี้: {sod} มิลลิกรัม\n\
        - พิกัดสถานที่ซื้อที่ต้องการ: {venue}\n\
        - ความต้องการเพิ่มเติมของผู้ใช้: {pref}\n\n\
        กฎความแม่นยำสำคัญมาก: ค่าแคลอรี่ต้องสอดคล้องกับสมการ (โปรตีน*4 + คาร์โบไฮเดรต*4 + ไขมัน*9) และค่าน้ำตาลต้องไม่เกินคาร์โบไฮเดรต!\n\
        ตอบเป็น JSON ภาษาไทยล้วนตามโครงสร้างนี้เท่านั้น:\n\
        {{\n\
          \"suggestions\": [\n\
            {{\n\
              \"title\": \"ชื่อเมนูพร้อมเทคนิคสั่งลดแคลอรี่\",\n\
              \"portion_label\": \"ปริมาณหน่วยไทย เช่น 1 จาน (ข้าว 1 ทัพพี) หรือ 1 ซอง + 2 ฟอง\",\n\
              \"calories\": 320,\n\
              \"protein_g\": 30.0,\n\
              \"carbs_g\": 28.0,\n\
              \"fat_g\": 9.5,\n\
              \"sodium_mg\": 550,\n\
              \"sugar_g\": 4.0,\n\
              \"where_to_find_th\": \"ระบุสถานที่ขายจริง เช่น 7-Eleven โซนตู้แช่อาหารพร้อมทาน, ร้านตามสั่งทั่วไป, Tops/Lotus's โซนสลัดบาร์\",\n\
              \"reason_th\": \"เหตุผลสั้นๆ จากนักกำหนดอาหารว่าทำไมเมนูนี้เหมาะกับโควตาที่เหลือ\"\n\
            }}\n\
          ]\n\
        }}",
        cal = budget_cal,
        max_cal = budget_cal + 70,
        pro = req.remaining_protein_g.max(15.0),
        carb = req.remaining_carbs_g.max(10.0),
        fat = req.remaining_fat_g.max(5.0),
        sod = sod_left,
        venue = venue_note,
        pref = pref_note,
    );

    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
        model
    );

    let payload = json!({
        "contents": [{ "parts": [{ "text": prompt }] }],
        "generationConfig": {
            "temperature": 0.45,
            "responseMimeType": "application/json"
        }
    });

    let res = client
        .post(&url)
        .header("x-goog-api-key", api_key)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("เชื่อมต่อ Gemini ไม่สำเร็จ: {}", e))?;

    if !res.status().is_success() {
        return Err(format!("รหัสตอบกลับ Gemini {}", res.status().as_u16()));
    }

    let body: Value = res
        .json()
        .await
        .map_err(|e| format!("อ่านข้อมูล JSON ไม่สำเร็จ: {}", e))?;

    let raw_text = extract_gemini_text(&body)?;
    let trimmed = strip_json_fences(raw_text);
    let parsed: GeminiSuggestWrapper = serde_json::from_str(trimmed)
        .map_err(|e| format!("แปลงรายการเมนูแนะนำไม่สำเร็จ: {}", e))?;

    let suggestions: Vec<NextMealSuggestion> = parsed
        .suggestions
        .unwrap_or_default()
        .into_iter()
        .filter_map(|s| {
            let title = s.title?.trim().to_string();
            if title.is_empty() {
                return None;
            }
            Some(
                NextMealSuggestion {
                    title,
                    portion_label: s
                        .portion_label
                        .unwrap_or_else(|| "1 มื้อพอดี".to_string()),
                    calories: s.calories.unwrap_or(300),
                    protein_g: s.protein_g.unwrap_or(25.0),
                    carbs_g: s.carbs_g.unwrap_or(28.0),
                    fat_g: s.fat_g.unwrap_or(8.0),
                    sodium_mg: s.sodium_mg.unwrap_or(550),
                    sugar_g: s.sugar_g.unwrap_or(4.0),
                    where_to_find_th: s
                        .where_to_find_th
                        .filter(|w| !w.trim().is_empty())
                        .unwrap_or_else(|| "ร้านอาหารทั่วไป / ร้านสะดวกซื้อ".to_string()),
                    reason_th: s.reason_th.unwrap_or_else(|| {
                        "สัดส่วนพลังงานและโปรตีนสอดคล้องกับโควตาที่เหลือของคุณ".to_string()
                    }),
                }
                .sanitized(),
            )
        })
        .collect();

    if suggestions.is_empty() {
        return Err("Gemini ไม่ได้ส่งรายการเมนูกลับมา".to_string());
    }

    Ok(AiMealSuggestResponse {
        suggestions,
        engine_used: format!("Gemini AI คิดเมนู & พิกัดร้าน ({})", model),
    })
}

fn build_clinical_prompt(mode: &str, extra_text: Option<&str>) -> String {
    let context_hint = extra_text
        .filter(|s| !s.trim().is_empty())
        .map(|s| format!("\nข้อมูลเพิ่มเติมจากผู้ใช้: {}", s.trim()))
        .unwrap_or_default();

    let task_instruction = match mode {
        "nutrition_label" => {
            "คุณคือนักกำหนดอาหารวิชาชีพ จงอ่าน 'กรอบข้อมูลโภชนาการ (Nutrition Facts)' บนฉลากสินค้าในรูปภาพอย่างแม่นยำ ดึงชื่อสินค้าหรือประเภทอาหาร หน่วยบริโภค พลังงาน (แคลอรี่) โปรตีน คาร์โบไฮเดรต ไขมัน โซเดียม (มิลลิกรัม) และน้ำตาล (กรัม) ต่อ 1 หน่วยบริโภค"
        }
        "voice_text" => {
            "คุณคือนักกำหนดอาหารวิชาชีพด้านอาหารไทย จงแยกแยะรายการอาหารทั้งหมดจากข้อความเสียงพูดของผู้ใช้ ประเมินปริมาณเป็นหน่วยไทยที่เข้าใจง่าย (เช่น ทัพพี, ช้อนกินข้าว, ฟอง, ชิ้น, แก้ว, จาน) พร้อมคำนวณแคลอรี่ โปรตีน คาร์โบไฮเดรต ไขมัน โซเดียม (มก.) และน้ำตาล (กรัม) โดยห้ามนับข้าวซ้ำซ้อน"
        }
        _ => {
            "คุณคือนักกำหนดอาหารวิชาชีพผู้เชี่ยวชาญอาหารไทย จงวิเคราะห์อาหารและเครื่องดื่ม 'ทุกอย่างทั้งหมด' ที่ปรากฏในรูปถ่าย แยกเป็นรายการย่อยแต่ละองค์ประกอบ (เช่น ข้าวสวย/ข้าวกล้องกี่ทัพพี [1 ทัพพี = คาร์บ 18g โปรตีน 2g ~80 แคล], กับข้าวแต่ละชนิดกี่ช้อนกินข้าว, ไข่ดาว/ไข่ต้ม, น้ำแกงกะทิ/น้ำมันผัด, เครื่องดื่ม) คำนวณแคลอรี่ โปรตีน คาร์โบไฮเดรต ไขมัน โซเดียม (มก.) และน้ำตาล (กรัม) โดยแคลอรี่ต้องเท่ากับ (โปรตีน*4 + คาร์โบไฮเดรต*4 + ไขมัน*9) และน้ำตาลต้องไม่เกินคาร์โบไฮเดรต"
        }
    };

    format!(
        "{task}{hint}\n\nตอบกลับเป็น JSON ภาษาไทยล้วนเท่านั้นตามโครงสร้างนี้:\n{{\n  \"meal_title\": \"ชื่อสรุปมื้ออาหารภาษาไทย\",\n  \"items\": [\n    {{\n      \"name\": \"ชื่อองค์ประกอบอาหารภาษาไทย\",\n      \"portion_unit\": \"ทัพพี หรือ ช้อนกินข้าว หรือ ฟอง หรือ ชิ้น หรือ แก้ว หรือ ซอง\",\n      \"portion_amount\": 1.0,\n      \"calories\": 244,\n      \"protein_g\": 18.0,\n      \"carbs_g\": 25.0,\n      \"fat_g\": 8.0,\n      \"sodium_mg\": 550,\n      \"sugar_g\": 3.0\n    }}\n  ],\n  \"dietitian_tip\": \"คำแนะนำสั้นๆ เชิงบวกจากนักกำหนดอาหาร 1-2 ประโยค\",\n  \"confidence_pct\": 92\n}}",
        task = task_instruction,
        hint = context_hint
    )
}

fn extract_gemini_text(body: &Value) -> Result<&str, String> {
    body["candidates"][0]["content"]["parts"]
        .as_array()
        .and_then(|arr| {
            arr.iter().rev().find_map(|p| {
                if p["thought"].as_bool() == Some(true) {
                    None
                } else {
                    p["text"].as_str()
                }
            })
        })
        .ok_or_else(|| "ไม่พบข้อความผลลัพธ์จาก Gemini".to_string())
}

async fn call_gemini_vision(
    client: &reqwest::Client,
    api_key: &str,
    model: &str,
    req: &AiAnalysisRequest,
) -> Result<AiAnalysisResponse, String> {
    let prompt = build_clinical_prompt(&req.mode, req.text_prompt.as_deref());

    let mut parts: Vec<Value> = Vec::new();
    if let Some(b64) = req.image_base64.as_ref().filter(|s| !s.is_empty()) {
        let clean_b64 = b64
            .split_once(",")
            .map(|(_, data)| data)
            .unwrap_or(b64.as_str());
        let mime = req
            .mime_type
            .as_deref()
            .filter(|m| !m.is_empty())
            .unwrap_or("image/jpeg");
        parts.push(json!({
            "inline_data": {
                "mime_type": mime,
                "data": clean_b64
            }
        }));
    }
    parts.push(json!({ "text": prompt }));

    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
        model
    );

    let payload = json!({
        "contents": [{ "parts": parts }],
        "generationConfig": {
            "temperature": 0.2,
            "responseMimeType": "application/json"
        }
    });

    let res = client
        .post(&url)
        .header("x-goog-api-key", api_key)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("เชื่อมต่อ Gemini ไม่สำเร็จ: {}", e))?;

    if !res.status().is_success() {
        return Err(format!("รหัสตอบกลับ Gemini {}", res.status().as_u16()));
    }

    let body: Value = res
        .json()
        .await
        .map_err(|e| format!("อ่านข้อมูล JSON ไม่สำเร็จ: {}", e))?;

    let raw_text = extract_gemini_text(&body)?;
    let trimmed = strip_json_fences(raw_text);
    let parsed: GeminiRawOutput = serde_json::from_str(trimmed)
        .map_err(|e| format!("แปลงโครงสร้างโภชนาการไม่สำเร็จ: {}", e))?;

    let items: Vec<AnalyzedFoodItem> = parsed
        .items
        .unwrap_or_default()
        .into_iter()
        .map(|it| {
            reconcile_food_item_macros(AnalyzedFoodItem {
                name: it.name.unwrap_or_else(|| "รายการอาหาร".to_string()),
                portion_unit: it.portion_unit.unwrap_or_else(|| "ส่วน".to_string()),
                portion_amount: it.portion_amount.unwrap_or(1.0).max(0.1),
                calories: it.calories.unwrap_or(0),
                protein_g: it.protein_g.unwrap_or(8.0).max(0.0),
                carbs_g: it.carbs_g.unwrap_or(15.0).max(0.0),
                fat_g: it.fat_g.unwrap_or(5.0).max(0.0),
                sodium_mg: it.sodium_mg.unwrap_or(300).max(0),
                sugar_g: it.sugar_g.unwrap_or(2.0).max(0.0),
            })
        })
        .collect();

    if items.is_empty() {
        return Err("Gemini ไม่พบรายการอาหารในภาพ".to_string());
    }

    Ok(AiAnalysisResponse {
        meal_title: parsed
            .meal_title
            .unwrap_or_else(|| items[0].name.clone()),
        items,
        dietitian_tip: parsed.dietitian_tip.unwrap_or_else(|| {
            "ปรับปริมาณทัพพีหรือช้อนด้านล่างให้ตรงกับที่ทานจริงก่อนกดบันทึกได้ครับ".to_string()
        }),
        engine_used: format!("Gemini Cloud ({})", model),
        confidence_pct: parsed.confidence_pct.unwrap_or(94),
    })
}

fn strip_json_fences(raw: &str) -> &str {
    let t = raw.trim();
    let without_start = t
        .strip_prefix("```json")
        .or_else(|| t.strip_prefix("```"))
        .unwrap_or(t)
        .trim();
    without_start
        .strip_suffix("```")
        .unwrap_or(without_start)
        .trim()
}

fn fallback_analysis(req: &AiAnalysisRequest) -> AiAnalysisResponse {
    if let Some(txt) = req.text_prompt.as_deref().filter(|t| !t.trim().is_empty()) {
        return parse_thai_meal_description(txt);
    }

    if req.mode == "nutrition_label" {
        return AiAnalysisResponse {
            meal_title: "ข้อมูลจากฉลากโภชนาการสินค้า".to_string(),
            items: vec![reconcile_food_item_macros(AnalyzedFoodItem {
                name: "ผลิตภัณฑ์อาหาร/เครื่องดื่มตามฉลาก (ปรับตัวเลขได้)".to_string(),
                portion_unit: "หน่วยบริโภค".to_string(),
                portion_amount: 1.0,
                calories: 161,
                protein_g: 14.0,
                carbs_g: 16.0,
                fat_g: 4.5,
                sodium_mg: 240,
                sugar_g: 6.0,
            })],
            dietitian_tip: "เคล็ดลับอ่านฉลาก: เช็ก 'จำนวนหน่วยบริโภคต่อซอง' เสมอ หากซองหนึ่งมี 2 หน่วยบริโภคและทานหมดซอง ให้กด + ปรับปริมาณเป็น 2 เท่าครับ".to_string(),
            engine_used: "โหมดต้นแบบฉลากโภชนาการ".to_string(),
            confidence_pct: 82,
        };
    }

    AiAnalysisResponse {
        meal_title: "จานอาหารไทยผสม (ข้าว + กับข้าวโปรตีน + ไข่ต้ม)".to_string(),
        items: vec![
            reconcile_food_item_macros(AnalyzedFoodItem {
                name: "ข้าวสวยหอมมะลิ".to_string(),
                portion_unit: "ทัพพี".to_string(),
                portion_amount: 1.5,
                calories: 124,
                protein_g: 3.0,
                carbs_g: 27.0,
                fat_g: 0.5,
                sodium_mg: 10,
                sugar_g: 0.2,
            }),
            reconcile_food_item_macros(AnalyzedFoodItem {
                name: "กับข้าวเนื้อสัตว์ผัดสมุนไพรไทย".to_string(),
                portion_unit: "ช้อนกินข้าว".to_string(),
                portion_amount: 4.0,
                calories: 215,
                protein_g: 22.0,
                carbs_g: 7.0,
                fat_g: 11.0,
                sodium_mg: 820,
                sugar_g: 3.5,
            }),
            reconcile_food_item_macros(AnalyzedFoodItem {
                name: "ไข่ต้ม / โปรตีนเสริม".to_string(),
                portion_unit: "ฟอง".to_string(),
                portion_amount: 1.0,
                calories: 75,
                protein_g: 7.0,
                carbs_g: 0.6,
                fat_g: 5.0,
                sodium_mg: 65,
                sugar_g: 0.0,
            }),
        ],
        dietitian_tip: "สามารถปรับเพิ่มหรือลดจำนวนทัพพีและช้อนด้านล่างให้ตรงกับปริมาณที่ทานจริงก่อนกดบันทึกได้ครับ".to_string(),
        engine_used: "โหมดวิเคราะห์จานอาหารไทยมาตรฐาน".to_string(),
        confidence_pct: 85,
    }
}
