use axum::{
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use hoondee_shared::{
    parse_thai_meal_description, AiAnalysisRequest, AiAnalysisResponse, AnalyzedFoodItem,
    PublicRuntimeConfig,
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
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);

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
        .with_state(state);

    let static_service = ServeDir::new(&dist_dir).not_found_service(ServeFile::new(index_file));

    let app = Router::new()
        .nest("/api", api_routes)
        .fallback_service(static_service)
        .layer(cors);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    println!(
        "🌿 เซิร์ฟเวอร์ 'หุ่นดี' (Pure Rust Axum) พร้อมให้บริการที่ http://localhost:{}",
        port
    );
    println!("📁 เสิร์ฟไฟล์หน้าเว็บ WASM จาก: {}", dist_dir.display());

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
    let header_key = headers
        .get("x-gemini-api-key")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let active_key = header_key.or_else(|| state.gemini_api_key.clone());

    if let Some(api_key) = active_key {
        match call_gemini_vision(&state.http_client, &api_key, &state.gemini_model, &req).await {
            Ok(resp) => return (StatusCode::OK, Json(resp)).into_response(),
            Err(err_msg) => {
                eprintln!("Gemini Cloud API warning: {}", err_msg);
                // หากคีย์มีปัญหาหรือโควตาเต็ม ยังส่งผลลัพธ์สำรองภาษาไทยกลับไปไม่ให้ผู้ใช้ค้าง
                let mut fallback = fallback_analysis(&req);
                fallback.engine_used = format!("ระบบสำรองในเครื่อง ({})", err_msg);
                return (StatusCode::OK, Json(fallback)).into_response();
            }
        }
    }

    let fallback = fallback_analysis(&req);
    (StatusCode::OK, Json(fallback)).into_response()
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
            "คุณคือนักกำหนดอาหารวิชาชีพด้านอาหารไทย จงแยกแยะรายการอาหารทั้งหมดจากข้อความเสียงพูดของผู้ใช้ ประเมินปริมาณเป็นหน่วยไทยที่เข้าใจง่าย (เช่น ทัพพี, ช้อนกินข้าว, ฟอง, ชิ้น, แก้ว, จาน) พร้อมคำนวณแคลอรี่ โปรตีน คาร์โบไฮเดรต ไขมัน โซเดียม (มก.) และน้ำตาล (กรัม)"
        }
        _ => {
            "คุณคือนักกำหนดอาหารวิชาชีพผู้เชี่ยวชาญอาหารไทย จงวิเคราะห์อาหารและเครื่องดื่ม 'ทุกอย่างทั้งหมด' ที่ปรากฏในรูปถ่าย แยกเป็นรายการย่อยแต่ละองค์ประกอบ (เช่น ข้าวสวย/ข้าวกล้องกี่ทัพพี, กับข้าวแต่ละชนิดกี่ช้อนกินข้าว, ไข่ดาว/ไข่ต้ม, น้ำแกงกะทิ/น้ำมันผัด, เครื่องดื่ม) คำนวณพลังงาน (แคลอรี่) โปรตีน คาร์โบไฮเดรต ไขมัน โซเดียม (มก.) และน้ำตาล (กรัม) ตามเกณฑ์อาหารแลกเปลี่ยนกรมอนามัย"
        }
    };

    format!(
        "{task}{hint}\n\nตอบกลับเป็น JSON ภาษาไทยล้วนเท่านั้นตามโครงสร้างนี้:\n{{\n  \"meal_title\": \"ชื่อสรุปมื้ออาหารภาษาไทย\",\n  \"items\": [\n    {{\n      \"name\": \"ชื่อองค์ประกอบอาหารภาษาไทย\",\n      \"portion_unit\": \"ทัพพี หรือ ช้อนกินข้าว หรือ ฟอง หรือ ชิ้น หรือ แก้ว หรือ ซอง\",\n      \"portion_amount\": 1.0,\n      \"calories\": 250,\n      \"protein_g\": 18.0,\n      \"carbs_g\": 25.0,\n      \"fat_g\": 8.0,\n      \"sodium_mg\": 550,\n      \"sugar_g\": 3.0\n    }}\n  ],\n  \"dietitian_tip\": \"คำแนะนำสั้นๆ เชิงบวกจากนักกำหนดอาหาร 1-2 ประโยค\",\n  \"confidence_pct\": 92\n}}",
        task = task_instruction,
        hint = context_hint
    )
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

    let raw_text = body["candidates"][0]["content"]["parts"]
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
        .ok_or_else(|| "ไม่พบข้อความผลลัพธ์จาก Gemini".to_string())?;

    let trimmed = strip_json_fences(raw_text);
    let parsed: GeminiRawOutput = serde_json::from_str(trimmed)
        .map_err(|e| format!("แปลงโครงสร้างโภชนาการไม่สำเร็จ: {}", e))?;

    let items: Vec<AnalyzedFoodItem> = parsed
        .items
        .unwrap_or_default()
        .into_iter()
        .map(|it| AnalyzedFoodItem {
            name: it.name.unwrap_or_else(|| "รายการอาหาร".to_string()),
            portion_unit: it.portion_unit.unwrap_or_else(|| "ส่วน".to_string()),
            portion_amount: it.portion_amount.unwrap_or(1.0).max(0.1),
            calories: it.calories.unwrap_or(150).max(0),
            protein_g: it.protein_g.unwrap_or(8.0).max(0.0),
            carbs_g: it.carbs_g.unwrap_or(15.0).max(0.0),
            fat_g: it.fat_g.unwrap_or(5.0).max(0.0),
            sodium_mg: it.sodium_mg.unwrap_or(300).max(0),
            sugar_g: it.sugar_g.unwrap_or(2.0).max(0.0),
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
        confidence_pct: parsed.confidence_pct.unwrap_or(92),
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
            items: vec![AnalyzedFoodItem {
                name: "ผลิตภัณฑ์อาหาร/เครื่องดื่มตามฉลาก (ปรับตัวเลขได้)".to_string(),
                portion_unit: "หน่วยบริโภค".to_string(),
                portion_amount: 1.0,
                calories: 160,
                protein_g: 14.0,
                carbs_g: 16.0,
                fat_g: 4.5,
                sodium_mg: 240,
                sugar_g: 6.0,
            }],
            dietitian_tip: "เคล็ดลับอ่านฉลาก: เช็ก 'จำนวนหน่วยบริโภคต่อซอง' เสมอ หากซองหนึ่งมี 2 หน่วยบริโภคและทานหมดซอง ให้กด + ปรับปริมาณเป็น 2 เท่าครับ (ใส่คีย์ Gemini ในหน้าตั้งค่าหรือเปิดบน Chrome ที่มี Gemini Nano เพื่อให้อ่านตัวเลขจากรูปฉลากอัตโนมัติ)".to_string(),
            engine_used: "โหมดต้นแบบฉลากโภชนาการ (รอเชื่อม Gemini Nano / คีย์ Gemini)".to_string(),
            confidence_pct: 80,
        };
    }

    AiAnalysisResponse {
        meal_title: "จานอาหารไทยผสม (ข้าว + กับข้าวโปรตีน + ผัก)".to_string(),
        items: vec![
            AnalyzedFoodItem {
                name: "ข้าวสวยหอมมะลิ".to_string(),
                portion_unit: "ทัพพี".to_string(),
                portion_amount: 1.5,
                calories: 120,
                protein_g: 3.0,
                carbs_g: 27.0,
                fat_g: 0.6,
                sodium_mg: 10,
                sugar_g: 0.2,
            },
            AnalyzedFoodItem {
                name: "กับข้าวเนื้อสัตว์ผัดสมุนไพรไทย".to_string(),
                portion_unit: "ช้อนกินข้าว".to_string(),
                portion_amount: 4.0,
                calories: 215,
                protein_g: 22.0,
                carbs_g: 7.0,
                fat_g: 11.0,
                sodium_mg: 820,
                sugar_g: 3.5,
            },
            AnalyzedFoodItem {
                name: "ไข่ต้ม / โปรตีนเสริม".to_string(),
                portion_unit: "ฟอง".to_string(),
                portion_amount: 1.0,
                calories: 75,
                protein_g: 7.0,
                carbs_g: 0.6,
                fat_g: 5.0,
                sodium_mg: 65,
                sugar_g: 0.0,
            },
        ],
        dietitian_tip: "เปิดผ่าน Chrome Desktop ที่เปิดใช้ Gemini Nano หรือใส่คีย์ Gemini API ฟรีในแท็บ 'ตั้งค่า & บัญชี' เพื่อให้ AI สแกนแยกเมนูจริงจากภาพถ่ายได้ทุกจานบนมือถือและคอมพิวเตอร์ครับ".to_string(),
        engine_used: "โหมดจำลองจานอาหารไทย (พร้อมเชื่อม Chrome Gemini Nano / Cloud API)".to_string(),
        confidence_pct: 82,
    }
}
