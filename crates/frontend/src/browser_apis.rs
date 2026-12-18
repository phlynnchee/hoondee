use hoondee_shared::{
    days_to_ymd, reconcile_food_item_macros, AiAnalysisResponse, AiMealSuggestRequest,
    AiMealSuggestResponse, AnalyzedFoodItem, AppStateData, NextMealSuggestion,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

const KEY_STATE: &str = "hoondee_state_v1";
const KEY_PHOTOS: &str = "hoondee_photos_v1";
const KEY_AUTH: &str = "hoondee_auth_v1";
const KEY_GEMINI: &str = "hoondee_gemini_key_v1";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuthSession {
    pub access_token: String,
    pub refresh_token: String,
    pub user_id: String,
    pub email: String,
}

#[derive(Debug, Clone)]
pub struct ProcessedImage {
    pub ai_data_url: String,
    pub thumb_data_url: String,
    pub canvas: web_sys::HtmlCanvasElement,
}

fn local_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

pub fn now_epoch_ms() -> f64 {
    js_sys::Date::now()
}

pub fn today_ymd_local() -> String {
    let d = js_sys::Date::new_0();
    let y = d.get_full_year() as i32;
    let m = (d.get_month() + 1) as u32;
    let day = d.get_date() as u32;
    if y < 2000 {
        days_to_ymd(20804)
    } else {
        format!("{:04}-{:02}-{:02}", y, m, day)
    }
}

pub fn generate_client_id(prefix: &str) -> String {
    let ts = (js_sys::Date::now() as u64) % 10_000_000_000;
    let rnd = (js_sys::Math::random() * 1_000_000.0) as u64;
    format!("{}_{}_{}", prefix, ts, rnd)
}

pub fn load_app_state() -> AppStateData {
    local_storage()
        .and_then(|s| s.get_item(KEY_STATE).ok().flatten())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_app_state(state: &AppStateData) {
    if let (Some(storage), Ok(json)) = (local_storage(), serde_json::to_string(state)) {
        let _ = storage.set_item(KEY_STATE, &json);
    }
}

pub fn load_auth_session() -> Option<AuthSession> {
    local_storage()
        .and_then(|s| s.get_item(KEY_AUTH).ok().flatten())
        .and_then(|raw| serde_json::from_str(&raw).ok())
}

pub fn save_auth_session(sess: Option<&AuthSession>) {
    if let Some(storage) = local_storage() {
        match sess {
            Some(s) => {
                if let Ok(json) = serde_json::to_string(s) {
                    let _ = storage.set_item(KEY_AUTH, &json);
                }
            }
            None => {
                let _ = storage.remove_item(KEY_AUTH);
            }
        }
    }
}

pub fn load_personal_gemini_key() -> String {
    local_storage()
        .and_then(|s| s.get_item(KEY_GEMINI).ok().flatten())
        .unwrap_or_default()
}

pub fn save_personal_gemini_key(key: &str) {
    if let Some(storage) = local_storage() {
        let trimmed = key.trim();
        if trimmed.is_empty() {
            let _ = storage.remove_item(KEY_GEMINI);
        } else {
            let _ = storage.set_item(KEY_GEMINI, trimmed);
        }
    }
}

/// ข้อ 3.2: เก็บรูปถ่ายขนาดย่อไว้เฉพาะในเบราว์เซอร์เครื่องตัวเอง (จำกัด 35 รูปล่าสุดเพื่อความเร็ว) ไม่ซิงก์ไฟล์รูปขึ้น Supabase
pub fn load_local_thumbnails() -> BTreeMap<String, String> {
    local_storage()
        .and_then(|s| s.get_item(KEY_PHOTOS).ok().flatten())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_local_thumbnail(entry_id: &str, thumb_data_url: &str) {
    if thumb_data_url.is_empty() {
        return;
    }
    let mut map = load_local_thumbnails();
    map.insert(entry_id.to_string(), thumb_data_url.to_string());
    while map.len() > 35 {
        if let Some(first_key) = map.keys().next().cloned() {
            map.remove(&first_key);
        } else {
            break;
        }
    }
    if let (Some(storage), Ok(json)) = (local_storage(), serde_json::to_string(&map)) {
        let _ = storage.set_item(KEY_PHOTOS, &json);
    }
}

pub fn register_pwa_service_worker() {
    if let Some(win) = web_sys::window() {
        let nav = win.navigator();
        if let Ok(sw) = js_sys::Reflect::get(&nav, &JsValue::from_str("serviceWorker")) {
            if !sw.is_undefined() && !sw.is_null() {
                if let Ok(reg_fn_val) = js_sys::Reflect::get(&sw, &JsValue::from_str("register")) {
                    if let Ok(reg_fn) = reg_fn_val.dyn_into::<js_sys::Function>() {
                        let _ = reg_fn.call1(&sw, &JsValue::from_str("/sw.js"));
                    }
                }
            }
        }
    }
}

/// อ่านไฟล์รูปจากกล้องหรืออัปโหลด แล้วใช้ Rust WASM + HTML5 Canvas ย่อขนาดทั้งสำหรับส่ง AI และเก็บ Thumbnail
pub async fn read_and_resize_image_file(file: web_sys::File) -> Result<ProcessedImage, String> {
    let data_url = read_file_as_data_url(&file).await?;
    let img = load_html_image(&data_url).await?;

    let ai_canvas = render_scaled_canvas(&img, 920)?;
    let ai_data_url = ai_canvas
        .to_data_url_with_type_and_encoder_options("image/jpeg", &JsValue::from_f64(0.82))
        .map_err(|_| "ย่อภาพสำหรับ AI ไม่สำเร็จ".to_string())?;

    let thumb_canvas = render_scaled_canvas(&img, 240)?;
    let thumb_data_url = thumb_canvas
        .to_data_url_with_type_and_encoder_options("image/jpeg", &JsValue::from_f64(0.62))
        .map_err(|_| "สร้างภาพตัวอย่างขนาดย่อไม่สำเร็จ".to_string())?;

    Ok(ProcessedImage {
        ai_data_url,
        thumb_data_url,
        canvas: ai_canvas,
    })
}

async fn read_file_as_data_url(file: &web_sys::File) -> Result<String, String> {
    let reader = web_sys::FileReader::new().map_err(|_| "เปิด FileReader ไม่สำเร็จ".to_string())?;
    let reader_clone = reader.clone();

    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        let r_ok = reader_clone.clone();
        let reject_load = reject.clone();
        let onload = Closure::once(Box::new(move |_e: web_sys::ProgressEvent| {
            if let Ok(res) = r_ok.result() {
                let _ = resolve.call1(&JsValue::NULL, &res);
            } else {
                let _ = reject_load.call1(&JsValue::NULL, &JsValue::from_str("อ่านข้อมูลรูปไม่สำเร็จ"));
            }
        }) as Box<dyn FnOnce(_)>);

        let onerr = Closure::once(Box::new(move |_e: web_sys::ProgressEvent| {
            let _ = reject.call1(&JsValue::NULL, &JsValue::from_str("เกิดข้อผิดพลาดขณะอ่านไฟล์รูป"));
        }) as Box<dyn FnOnce(_)>);

        reader_clone.set_onload(Some(onload.as_ref().unchecked_ref()));
        reader_clone.set_onerror(Some(onerr.as_ref().unchecked_ref()));
        onload.forget();
        onerr.forget();
    });

    reader
        .read_as_data_url(file)
        .map_err(|_| "เริ่มอ่านไฟล์รูปไม่สำเร็จ".to_string())?;

    let val = JsFuture::from(promise)
        .await
        .map_err(|_| "โหลดไฟล์รูปภาพไม่สำเร็จ".to_string())?;
    val.as_string().ok_or_else(|| "ข้อมูลภาพไม่ถูกต้อง".to_string())
}

async fn load_html_image(src: &str) -> Result<web_sys::HtmlImageElement, String> {
    let img = web_sys::HtmlImageElement::new().map_err(|_| "สร้างอิลิเมนต์รูปไม่สำเร็จ".to_string())?;
    let img_clone = img.clone();

    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        let onload = Closure::once(Box::new(move |_e: web_sys::Event| {
            let _ = resolve.call1(&JsValue::NULL, &JsValue::TRUE);
        }) as Box<dyn FnOnce(_)>);
        let onerr = Closure::once(Box::new(move |_e: web_sys::Event| {
            let _ = reject.call1(&JsValue::NULL, &JsValue::from_str("รูปแบบไฟล์ภาพไม่รองรับ"));
        }) as Box<dyn FnOnce(_)>);
        img_clone.set_onload(Some(onload.as_ref().unchecked_ref()));
        img_clone.set_onerror(Some(onerr.as_ref().unchecked_ref()));
        onload.forget();
        onerr.forget();
    });

    img.set_src(src);
    JsFuture::from(promise)
        .await
        .map_err(|_| "ถอดรหัสรูปภาพไม่สำเร็จ".to_string())?;
    Ok(img)
}

fn render_scaled_canvas(
    img: &web_sys::HtmlImageElement,
    max_dim: u32,
) -> Result<web_sys::HtmlCanvasElement, String> {
    let doc = web_sys::window()
        .and_then(|w| w.document())
        .ok_or_else(|| "ไม่พบ Document".to_string())?;
    let el = doc
        .create_element("canvas")
        .map_err(|_| "สร้าง Canvas ไม่สำเร็จ".to_string())?;
    let canvas: web_sys::HtmlCanvasElement = el
        .dyn_into()
        .map_err(|_| "แปลงเป็น Canvas ไม่สำเร็จ".to_string())?;

    let w = img.natural_width().max(1);
    let h = img.natural_height().max(1);
    let (tw, th) = if w > max_dim || h > max_dim {
        if w >= h {
            let nh = ((h as f64) * (max_dim as f64) / (w as f64)).round() as u32;
            (max_dim, nh.max(1))
        } else {
            let nw = ((w as f64) * (max_dim as f64) / (h as f64)).round() as u32;
            (nw.max(1), max_dim)
        }
    } else {
        (w, h)
    };

    canvas.set_width(tw);
    canvas.set_height(th);

    let ctx_obj = canvas
        .get_context("2d")
        .map_err(|_| "เปิด 2D Context ไม่สำเร็จ".to_string())?
        .ok_or_else(|| "ไม่พบ 2D Context".to_string())?;
    let ctx: web_sys::CanvasRenderingContext2d = ctx_obj
        .dyn_into()
        .map_err(|_| "แปลง Context ไม่สำเร็จ".to_string())?;

    ctx.draw_image_with_html_image_element_and_dw_and_dh(img, 0.0, 0.0, tw as f64, th as f64)
        .map_err(|_| "วาดรูปลง Canvas ไม่สำเร็จ".to_string())?;
    Ok(canvas)
}

/// ตรวจสอบความพร้อมของ Chrome Built-in AI (Gemini Nano — window.LanguageModel)
pub async fn check_chrome_gemini_nano_status() -> String {
    let Some(win) = web_sys::window() else {
        return "ไม่พบสภาพแวดล้อมเบราว์เซอร์".to_string();
    };
    let lm = js_sys::Reflect::get(&win, &JsValue::from_str("LanguageModel")).unwrap_or(JsValue::UNDEFINED);
    if lm.is_undefined() || lm.is_null() {
        return "เบราว์เซอร์นี้ไม่มี Gemini Nano ในตัว • ระบบใช้โหมดไฮบริด Cloud อัตโนมัติ".to_string();
    }
    if let Ok(avail_fn_val) = js_sys::Reflect::get(&lm, &JsValue::from_str("availability")) {
        if let Ok(avail_fn) = avail_fn_val.dyn_into::<js_sys::Function>() {
            if let Ok(promise_val) = avail_fn.call0(&lm) {
                if let Ok(promise) = promise_val.dyn_into::<js_sys::Promise>() {
                    if let Ok(res) = JsFuture::from(promise).await {
                        if let Some(status) = res.as_string() {
                            if status == "available" || status == "readily" {
                                return "พร้อมใช้งาน: Gemini Nano ในตัว Chrome (คำนวณฟรีในเครื่อง 100%)".to_string();
                            }
                            return format!("ตรวจพบ Chrome AI (สถานะ: {}) • พร้อมสลับโหมดไฮบริดอัตโนมัติ", status);
                        }
                    }
                }
            }
        }
    }
    "ตรวจพบ Chrome Prompt API • พร้อมทำงานแบบไฮบริด".to_string()
}

/// โหมด ก (ลำดับที่ 1): เรียกใช้ Gemini Nano ที่ฝังอยู่ในตัว Chrome โดยตรงผ่าน Rust WASM (รองรับทั้งรูปภาพ Multimodal และข้อความ)
pub async fn try_chrome_builtin_gemini(
    canvas: Option<&web_sys::HtmlCanvasElement>,
    mode: &str,
    extra_text: Option<&str>,
) -> Result<AiAnalysisResponse, String> {
    let win = web_sys::window().ok_or_else(|| "ไม่พบหน้าต่างเบราว์เซอร์".to_string())?;
    let lm = js_sys::Reflect::get(&win, &JsValue::from_str("LanguageModel"))
        .map_err(|_| "ไม่พบ LanguageModel API".to_string())?;
    if lm.is_undefined() || lm.is_null() {
        return Err("Chrome เครื่องนี้ยังไม่ได้เปิดใช้งาน Built-in Gemini Nano".to_string());
    }

    let create_fn: js_sys::Function = js_sys::Reflect::get(&lm, &JsValue::from_str("create"))
        .map_err(|_| "ไม่พบ LanguageModel.create".to_string())?
        .dyn_into()
        .map_err(|_| "LanguageModel.create ไม่ใช่ฟังก์ชัน".to_string())?;

    let opts = js_sys::Object::new();
    let expected_inputs = js_sys::Array::new();
    let txt_type = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&txt_type, &JsValue::from_str("type"), &JsValue::from_str("text"));
    expected_inputs.push(&txt_type);

    if canvas.is_some() {
        let img_type = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&img_type, &JsValue::from_str("type"), &JsValue::from_str("image"));
        expected_inputs.push(&img_type);
    }
    let _ = js_sys::Reflect::set(&opts, &JsValue::from_str("expectedInputs"), &expected_inputs);

    let session_promise: js_sys::Promise = create_fn
        .call1(&lm, &opts)
        .map_err(|_| "สร้างเซสชัน Gemini Nano ไม่สำเร็จ".to_string())?
        .dyn_into()
        .map_err(|_| "ผลลัพธ์ create ไม่ใช่ Promise".to_string())?;

    let session = JsFuture::from(session_promise)
        .await
        .map_err(|_| "โมเดล Gemini Nano ใน Chrome ยังไม่พร้อมสำหรับรูปภาพ".to_string())?;

    let prompt_fn: js_sys::Function = js_sys::Reflect::get(&session, &JsValue::from_str("prompt"))
        .map_err(|_| "ไม่พบ session.prompt".to_string())?
        .dyn_into()
        .map_err(|_| "session.prompt ไม่ใช่ฟังก์ชัน".to_string())?;

    let hint = extra_text.unwrap_or("").trim();
    let instruction = match mode {
        "nutrition_label" => format!(
            "Read the Nutrition Facts label in the image carefully (extra user note: '{}'). Extract the real product name in Thai and exact nutrition numbers per 1 serving. Respond ONLY with a valid JSON object having keys: meal_title (Thai string), items (array of objects with keys: name [real Thai food name], portion_unit [Thai unit like ซอง/ขวด/หน่วยบริโภค], portion_amount [number], calories [integer kcal], protein_g [number], carbs_g [number], fat_g [number], sodium_mg [integer], sugar_g [number]), and dietitian_tip (short helpful Thai tip).",
            hint
        ),
        "voice_text" => format!(
            "You are a Thai clinical dietitian. Break down EVERY distinct food and drink mentioned in this Thai meal description into separate items: '{}'. Estimate accurate calories, protein_g, carbs_g, fat_g, sodium_mg, and sugar_g using Thai nutrition standards (1 ทัพพี rice = 80 kcal, 1 boiled egg = 75 kcal, unsweetened americano = 15 kcal). Respond ONLY with a valid JSON object having keys: meal_title (Thai summary), items (array of separate food items with keys: name [specific Thai dish name], portion_unit [ทัพพี/ช้อนกินข้าว/ฟอง/แก้ว/จาน], portion_amount [number], calories [integer], protein_g [number], carbs_g [number], fat_g [number], sodium_mg [integer], sugar_g [number]), and dietitian_tip (short Thai dietitian advice).",
            hint
        ),
        _ => format!(
            "You are a Thai clinical dietitian. Inspect the food photo carefully (extra user note: '{}') and identify ALL distinct food components visible on the plate/table separately (for example: rice, each main dish/meat/curry, egg, vegetables, drink). Estimate realistic Thai portions and nutrition. Respond ONLY with a valid JSON object having keys: meal_title (Thai summary of the meal), items (array of each separate food item visible, with keys: name [specific Thai food name], portion_unit [ทัพพี/ช้อนกินข้าว/ฟอง/ชิ้น/แก้ว], portion_amount [number], calories [integer], protein_g [number], carbs_g [number], fat_g [number], sodium_mg [integer], sugar_g [number]), and dietitian_tip (short positive Thai nutrition advice).",
            hint
        ),
    };

    let prompt_arg: JsValue = if let Some(cvs) = canvas {
        let msg = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&msg, &JsValue::from_str("role"), &JsValue::from_str("user"));
        let content_arr = js_sys::Array::new();

        let p_img = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&p_img, &JsValue::from_str("type"), &JsValue::from_str("image"));
        let _ = js_sys::Reflect::set(&p_img, &JsValue::from_str("value"), cvs);
        content_arr.push(&p_img);

        let p_txt = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&p_txt, &JsValue::from_str("type"), &JsValue::from_str("text"));
        let _ = js_sys::Reflect::set(&p_txt, &JsValue::from_str("value"), &JsValue::from_str(&instruction));
        content_arr.push(&p_txt);

        let _ = js_sys::Reflect::set(&msg, &JsValue::from_str("content"), &content_arr);
        let msgs = js_sys::Array::new();
        msgs.push(&msg);
        msgs.into()
    } else {
        JsValue::from_str(&instruction)
    };

    let schema_json = r#"{
      "type": "object",
      "required": ["meal_title", "items", "dietitian_tip"],
      "properties": {
        "meal_title": { "type": "string" },
        "dietitian_tip": { "type": "string" },
        "items": {
          "type": "array",
          "minItems": 1,
          "items": {
            "type": "object",
            "required": ["name", "portion_unit", "portion_amount", "calories", "protein_g", "carbs_g", "fat_g", "sodium_mg", "sugar_g"],
            "properties": {
              "name": { "type": "string" },
              "portion_unit": { "type": "string" },
              "portion_amount": { "type": "number" },
              "calories": { "type": "integer" },
              "protein_g": { "type": "number" },
              "carbs_g": { "type": "number" },
              "fat_g": { "type": "number" },
              "sodium_mg": { "type": "integer" },
              "sugar_g": { "type": "number" }
            }
          }
        }
      }
    }"#;

    let reply_promise_val = if let Ok(schema_obj) = js_sys::JSON::parse(schema_json) {
        let p_opts = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&p_opts, &JsValue::from_str("responseConstraint"), &schema_obj);
        prompt_fn
            .call2(&session, &prompt_arg, &p_opts)
            .or_else(|_| prompt_fn.call1(&session, &prompt_arg))
            .map_err(|_| "เรียกคำนวณผ่าน Gemini Nano ไม่สำเร็จ".to_string())?
    } else {
        prompt_fn
            .call1(&session, &prompt_arg)
            .map_err(|_| "เรียกคำนวณผ่าน Gemini Nano ไม่สำเร็จ".to_string())?
    };

    let reply_promise: js_sys::Promise = reply_promise_val
        .dyn_into()
        .map_err(|_| "ผลลัพธ์ prompt ไม่ใช่ Promise".to_string())?;

    let reply_val = JsFuture::from(reply_promise)
        .await
        .map_err(|_| "Gemini Nano ประมวลผลไม่สำเร็จ".to_string())?;

    let raw_str = reply_val
        .as_string()
        .ok_or_else(|| "ข้อความจาก Gemini Nano ว่างเปล่า".to_string())?;

    parse_nano_json_output(&raw_str)
}

fn parse_nano_json_output(raw: &str) -> Result<AiAnalysisResponse, String> {
    let start = raw.find('{').ok_or_else(|| "ไม่พบ JSON ในคำตอบ".to_string())?;
    let end = raw.rfind('}').ok_or_else(|| "JSON ไม่สมบูรณ์".to_string())?;
    let slice = &raw[start..=end];
    let v: Value = serde_json::from_str(slice).map_err(|e| format!("อ่าน JSON ไม่ได้: {}", e))?;

    let arr = v["items"]
        .as_array()
        .ok_or_else(|| "ไม่พบรายการอาหาร".to_string())?;
    let mut items = Vec::new();
    for it in arr {
        let name = it["name"].as_str().unwrap_or("").trim().to_string();
        if name.is_empty() || name == "ชื่ออาหาร" || name.contains("specific Thai") {
            return Err("โมเดลส่งค่าตัวอย่างกลับมา".to_string());
        }
        items.push(reconcile_food_item_macros(AnalyzedFoodItem {
            name,
            portion_unit: it["portion_unit"].as_str().unwrap_or("ส่วน").to_string(),
            portion_amount: it["portion_amount"].as_f64().unwrap_or(1.0).max(0.1),
            calories: it["calories"].as_i64().unwrap_or(0) as i32,
            protein_g: it["protein_g"].as_f64().unwrap_or(10.0),
            carbs_g: it["carbs_g"].as_f64().unwrap_or(18.0),
            fat_g: it["fat_g"].as_f64().unwrap_or(6.0),
            sodium_mg: it["sodium_mg"].as_i64().unwrap_or(400) as i32,
            sugar_g: it["sugar_g"].as_f64().unwrap_or(2.0),
        }));
    }
    if items.is_empty() {
        return Err("ไม่มีรายการอาหารใน JSON".to_string());
    }

    Ok(AiAnalysisResponse {
        meal_title: v["meal_title"]
            .as_str()
            .filter(|t| !t.trim().is_empty() && *t != "ชื่อมื้อภาษาไทย")
            .unwrap_or(&items[0].name)
            .to_string(),
        items,
        dietitian_tip: v["dietitian_tip"]
            .as_str()
            .filter(|t| !t.trim().is_empty() && *t != "คำแนะนำสั้นๆ")
            .unwrap_or("วิเคราะห์สำเร็จในเครื่องผ่าน Chrome Gemini Nano • ปรับปริมาณทัพพีก่อนบันทึกได้ครับ")
            .to_string(),
        engine_used: "Gemini Nano ในตัว Chrome (ประมวลผลฟรีในเครื่อง)".to_string(),
        confidence_pct: 92,
    })
}

/// โหมด ก (Hybrid): ให้ Gemini Nano ในตัว Chrome คิดเมนูควบคุมน้ำหนักพร้อมสถานที่ขาย (หากพร้อมใช้งาน)
pub async fn try_chrome_builtin_meal_suggestions(
    req: &AiMealSuggestRequest,
) -> Result<AiMealSuggestResponse, String> {
    let win = web_sys::window().ok_or_else(|| "ไม่พบหน้าต่างเบราว์เซอร์".to_string())?;
    let lm = js_sys::Reflect::get(&win, &JsValue::from_str("LanguageModel"))
        .map_err(|_| "ไม่พบ LanguageModel API".to_string())?;
    if lm.is_undefined() || lm.is_null() {
        return Err("ไม่มี Gemini Nano ในตัว Chrome".to_string());
    }

    let create_fn: js_sys::Function = js_sys::Reflect::get(&lm, &JsValue::from_str("create"))
        .map_err(|_| "ไม่พบ create".to_string())?
        .dyn_into()
        .map_err(|_| "create ไม่ใช่ฟังก์ชัน".to_string())?;

    let session_promise: js_sys::Promise = create_fn
        .call0(&lm)
        .map_err(|_| "สร้างเซสชันไม่สำเร็จ".to_string())?
        .dyn_into()
        .map_err(|_| "ผลลัพธ์ไม่ใช่ Promise".to_string())?;

    let session = JsFuture::from(session_promise)
        .await
        .map_err(|_| "Gemini Nano ไม่พร้อม".to_string())?;

    let prompt_fn: js_sys::Function = js_sys::Reflect::get(&session, &JsValue::from_str("prompt"))
        .map_err(|_| "ไม่พบ prompt".to_string())?
        .dyn_into()
        .map_err(|_| "prompt ไม่ใช่ฟังก์ชัน".to_string())?;

    let instruction = format!(
        "You are a Thai clinical dietitian. Suggest 3 realistic Thai weight-loss meals with exact places to buy in Thailand. Budget: ~{} kcal, protein needed: {:.0}g, venue preference: '{}', craving/request: '{}'. Respond ONLY with valid JSON object having key 'suggestions' (array of 3 objects, each having keys: title [Thai dish name], portion_label [Thai portion], calories [int], protein_g [number], carbs_g [number], fat_g [number], sodium_mg [int], sugar_g [number], where_to_find_th [specific store/place in Thailand like 7-Eleven, Tops, Lotus's, ร้านตามสั่ง, ตลาดนัด], reason_th [short Thai dietitian reason]).",
        req.remaining_kcal.clamp(160, 900),
        req.remaining_protein_g.max(15.0),
        req.venue_filter_th,
        req.preference_th
    );

    let schema_json = r#"{
      "type": "object",
      "required": ["suggestions"],
      "properties": {
        "suggestions": {
          "type": "array",
          "minItems": 2,
          "items": {
            "type": "object",
            "required": ["title", "portion_label", "calories", "protein_g", "carbs_g", "fat_g", "sodium_mg", "sugar_g", "where_to_find_th", "reason_th"],
            "properties": {
              "title": { "type": "string" },
              "portion_label": { "type": "string" },
              "calories": { "type": "integer" },
              "protein_g": { "type": "number" },
              "carbs_g": { "type": "number" },
              "fat_g": { "type": "number" },
              "sodium_mg": { "type": "integer" },
              "sugar_g": { "type": "number" },
              "where_to_find_th": { "type": "string" },
              "reason_th": { "type": "string" }
            }
          }
        }
      }
    }"#;

    let reply_promise_val = if let Ok(schema_obj) = js_sys::JSON::parse(schema_json) {
        let p_opts = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&p_opts, &JsValue::from_str("responseConstraint"), &schema_obj);
        prompt_fn
            .call2(&session, &JsValue::from_str(&instruction), &p_opts)
            .or_else(|_| prompt_fn.call1(&session, &JsValue::from_str(&instruction)))
            .map_err(|_| "เรียก prompt ไม่สำเร็จ".to_string())?
    } else {
        prompt_fn
            .call1(&session, &JsValue::from_str(&instruction))
            .map_err(|_| "เรียก prompt ไม่สำเร็จ".to_string())?
    };

    let reply_promise: js_sys::Promise = reply_promise_val.dyn_into().map_err(|_| "ไม่ใช่ Promise")?;
    let reply_val = JsFuture::from(reply_promise).await.map_err(|_| "ประมวลผลล้มเหลว")?;
    let raw = reply_val.as_string().ok_or("ว่างเปล่า")?;

    let s_idx = raw.find('{').ok_or("ไม่พบ JSON")?;
    let e_idx = raw.rfind('}').ok_or("JSON ไม่ครบ")?;
    let v: Value = serde_json::from_str(&raw[s_idx..=e_idx]).map_err(|_| "แปลง JSON ไม่ได้")?;
    let arr = v["suggestions"].as_array().ok_or("ไม่มี suggestions")?;

    let mut out = Vec::new();
    for it in arr {
        let title = it["title"].as_str().unwrap_or("").trim().to_string();
        let venue = it["where_to_find_th"].as_str().unwrap_or("").trim().to_string();
        if title.is_empty() || venue.is_empty() || title.contains("Thai dish") {
            return Err("ผลลัพธ์เป็นค่าตัวอย่าง".to_string());
        }
        out.push(
            NextMealSuggestion {
                title,
                portion_label: it["portion_label"].as_str().unwrap_or("1 มื้อพอดี").to_string(),
                calories: it["calories"].as_i64().unwrap_or(300) as i32,
                protein_g: it["protein_g"].as_f64().unwrap_or(25.0),
                carbs_g: it["carbs_g"].as_f64().unwrap_or(28.0),
                fat_g: it["fat_g"].as_f64().unwrap_or(8.0),
                sodium_mg: it["sodium_mg"].as_i64().unwrap_or(500) as i32,
                sugar_g: it["sugar_g"].as_f64().unwrap_or(4.0),
                where_to_find_th: venue,
                reason_th: it["reason_th"]
                    .as_str()
                    .unwrap_or("เหมาะสมกับโควตาแคลอรี่และโปรตีนที่เหลือของคุณ")
                    .to_string(),
            }
            .sanitized(),
        );
    }

    if out.is_empty() {
        return Err("ไม่มีเมนู".to_string());
    }
    Ok(AiMealSuggestResponse {
        suggestions: out,
        engine_used: "Gemini Nano ในตัว Chrome (คิดเมนู & พิกัดซื้อฟรีในเครื่อง)".to_string(),
    })
}

/// ฟีเจอร์ 1: สแกนบาร์โค้ดจากรูปภาพผ่าน Chrome BarcodeDetector API (หากเบราว์เซอร์รองรับ)
pub async fn detect_barcode_in_chrome(canvas: &web_sys::HtmlCanvasElement) -> Option<String> {
    let win = web_sys::window()?;
    let ctor_val = js_sys::Reflect::get(&win, &JsValue::from_str("BarcodeDetector")).ok()?;
    if ctor_val.is_undefined() || ctor_val.is_null() {
        return None;
    }
    let ctor: js_sys::Function = ctor_val.dyn_into().ok()?;
    let detector = js_sys::Reflect::construct(&ctor, &js_sys::Array::new()).ok()?;
    let detect_fn: js_sys::Function = js_sys::Reflect::get(&detector, &JsValue::from_str("detect"))
        .ok()?
        .dyn_into()
        .ok()?;
    let promise: js_sys::Promise = detect_fn.call1(&detector, canvas).ok()?.dyn_into().ok()?;
    let res = JsFuture::from(promise).await.ok()?;
    let arr: js_sys::Array = res.dyn_into().ok()?;
    if arr.length() == 0 {
        return None;
    }
    let first = arr.get(0);
    js_sys::Reflect::get(&first, &JsValue::from_str("rawValue"))
        .ok()
        .and_then(|v| v.as_string())
}

/// ค้นหาข้อมูลโภชนาการจากเลขบาร์โค้ดผ่าน OpenFoodFacts สาธารณะ
pub async fn fetch_openfoodfacts_barcode(code: &str) -> Result<AiAnalysisResponse, String> {
    let url = format!(
        "https://world.openfoodfacts.org/api/v2/product/{}.json",
        code.trim()
    );
    let resp = gloo_net::http::Request::get(&url)
        .send()
        .await
        .map_err(|_| "เชื่อมต่อฐานข้อมูลบาร์โค้ดสากลไม่สำเร็จ".to_string())?;
    let json: Value = resp
        .json()
        .await
        .map_err(|_| "อ่านข้อมูลสินค้าไม่สำเร็จ".to_string())?;

    if json["status"].as_i64().unwrap_or(0) != 1 {
        return Err("ไม่พบรหัสบาร์โค้ดนี้ในฐานข้อมูล ลองถ่ายรูปกรอบฉลากโภชนาการให้ Gemini อ่านแทนได้ครับ".to_string());
    }

    let prod = &json["product"];
    let name = prod["product_name_th"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| prod["product_name"].as_str())
        .unwrap_or("สินค้าสแกนบาร์โค้ด")
        .to_string();

    let nut = &prod["nutriments"];
    // ใช้หน่วยต่อหนึ่งบริโภค (_serving) ยกชุด หรือ ต่อ 100 กรัม (_100g) ยกชุด เพื่อป้องกันการผสมหน่วยข้ามกัน
    let use_serving = nut["energy-kcal_serving"].as_f64().is_some()
        && (nut["proteins_serving"].as_f64().is_some()
            || nut["carbohydrates_serving"].as_f64().is_some());

    let (unit_label, cal, pro, carb, fat, sugar, sod_g) = if use_serving {
        let sod = nut["sodium_serving"]
            .as_f64()
            .or_else(|| nut["salt_serving"].as_f64().map(|s| s / 2.5))
            .unwrap_or(0.15);
        (
            "หน่วยบริโภค",
            nut["energy-kcal_serving"].as_f64().unwrap_or(0.0).round() as i32,
            nut["proteins_serving"].as_f64().unwrap_or(0.0),
            nut["carbohydrates_serving"].as_f64().unwrap_or(0.0),
            nut["fat_serving"].as_f64().unwrap_or(0.0),
            nut["sugars_serving"].as_f64().unwrap_or(0.0),
            sod,
        )
    } else {
        let sod = nut["sodium_100g"]
            .as_f64()
            .or_else(|| nut["salt_100g"].as_f64().map(|s| s / 2.5))
            .unwrap_or(0.15);
        (
            "100 กรัม",
            nut["energy-kcal_100g"].as_f64().unwrap_or(140.0).round() as i32,
            nut["proteins_100g"].as_f64().unwrap_or(5.0),
            nut["carbohydrates_100g"].as_f64().unwrap_or(18.0),
            nut["fat_100g"].as_f64().unwrap_or(4.0),
            nut["sugars_100g"].as_f64().unwrap_or(5.0),
            sod,
        )
    };

    let clean_item = reconcile_food_item_macros(AnalyzedFoodItem {
        name: name.clone(),
        portion_unit: unit_label.to_string(),
        portion_amount: 1.0,
        calories: cal,
        protein_g: pro,
        carbs_g: carb,
        fat_g: fat,
        sodium_mg: (sod_g * 1000.0).round() as i32,
        sugar_g: sugar,
    });

    Ok(AiAnalysisResponse {
        meal_title: name,
        items: vec![clean_item],
        dietitian_tip: format!("ดึงข้อมูลจากบาร์โค้ด {} สำเร็จ (คำนวณต่อ {}) สามารถปรับจำนวนที่ทานจริงก่อนบันทึกได้ครับ", code, unit_label),
        engine_used: "สแกนบาร์โค้ดสินค้า (OpenFoodFacts)".to_string(),
        confidence_pct: 96,
    })
}

/// ฟีเจอร์ 2: รับคำสั่งเสียงพูดภาษาไทยผ่าน Chrome Web Speech API (th-TH)
pub fn start_thai_voice_input<F, E>(on_transcript: F, on_error: E)
where
    F: FnOnce(String) + 'static,
    E: FnOnce(String) + 'static,
{
    let Some(win) = web_sys::window() else {
        on_error("ไม่พบหน้าต่างเบราว์เซอร์".to_string());
        return;
    };

    let ctor_val = js_sys::Reflect::get(&win, &JsValue::from_str("SpeechRecognition"))
        .ok()
        .filter(|v| !v.is_undefined() && !v.is_null())
        .or_else(|| {
            js_sys::Reflect::get(&win, &JsValue::from_str("webkitSpeechRecognition"))
                .ok()
                .filter(|v| !v.is_undefined() && !v.is_null())
        });

    let Some(ctor_val) = ctor_val else {
        on_error("เบราว์เซอร์นี้ไม่รองรับการรับเสียงพูด แนะนำเปิดใช้งานผ่าน Google Chrome ครับ".to_string());
        return;
    };

    let Ok(ctor) = ctor_val.dyn_into::<js_sys::Function>() else {
        on_error("ไม่สามารถเริ่มต้นระบบรับเสียงได้".to_string());
        return;
    };

    let Ok(rec) = js_sys::Reflect::construct(&ctor, &js_sys::Array::new()) else {
        on_error("สร้างตัวรับเสียงไม่สำเร็จ".to_string());
        return;
    };

    let _ = js_sys::Reflect::set(&rec, &JsValue::from_str("lang"), &JsValue::from_str("th-TH"));
    let _ = js_sys::Reflect::set(&rec, &JsValue::from_str("interimResults"), &JsValue::FALSE);
    let _ = js_sys::Reflect::set(&rec, &JsValue::from_str("maxAlternatives"), &JsValue::from_f64(1.0));

    let on_result_cb = Closure::once(Box::new(move |event: JsValue| {
        let text = js_sys::Reflect::get(&event, &JsValue::from_str("results"))
            .ok()
            .and_then(|r| js_sys::Reflect::get(&r, &JsValue::from_f64(0.0)).ok())
            .and_then(|r0| js_sys::Reflect::get(&r0, &JsValue::from_f64(0.0)).ok())
            .and_then(|alt| js_sys::Reflect::get(&alt, &JsValue::from_str("transcript")).ok())
            .and_then(|t| t.as_string())
            .unwrap_or_default();
        on_transcript(text);
    }) as Box<dyn FnOnce(JsValue)>);

    let on_err_cb = Closure::once(Box::new(move |event: JsValue| {
        let code = js_sys::Reflect::get(&event, &JsValue::from_str("error"))
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_else(|| "ไม่ได้ยินเสียงพูด".to_string());
        on_error(format!("รับเสียงไม่สำเร็จ ({}) กรุณาอนุญาตการใช้ไมโครโฟนใน Chrome", code));
    }) as Box<dyn FnOnce(JsValue)>);

    let _ = js_sys::Reflect::set(&rec, &JsValue::from_str("onresult"), on_result_cb.as_ref());
    let _ = js_sys::Reflect::set(&rec, &JsValue::from_str("onerror"), on_err_cb.as_ref());
    on_result_cb.forget();
    on_err_cb.forget();

    if let Ok(start_fn_val) = js_sys::Reflect::get(&rec, &JsValue::from_str("start")) {
        if let Ok(start_fn) = start_fn_val.dyn_into::<js_sys::Function>() {
            let _ = start_fn.call0(&rec);
        }
    }
}

/// ฟีเจอร์ 7: สร้างและดาวน์โหลดรูปการ์ดสรุปความสำเร็จโทนสีเขียวมิ้นต์ (.PNG) ด้วย Rust WASM Canvas
pub fn download_mint_progress_card(
    display_name: &str,
    streak_days: usize,
    weight_delta_kg: f64,
    today_cal: i32,
    target_cal: i32,
    today_pro_g: f64,
    target_pro_g: i32,
    water_glasses: u8,
) -> Result<(), String> {
    let doc = web_sys::window()
        .and_then(|w| w.document())
        .ok_or_else(|| "ไม่พบ Document".to_string())?;
    let canvas: web_sys::HtmlCanvasElement = doc
        .create_element("canvas")
        .map_err(|_| "สร้าง Canvas ไม่สำเร็จ")?
        .dyn_into()
        .map_err(|_| "แปลง Canvas ไม่สำเร็จ")?;

    canvas.set_width(720);
    canvas.set_height(860);

    let ctx: web_sys::CanvasRenderingContext2d = canvas
        .get_context("2d")
        .map_err(|_| "เปิด Context ไม่ได้")?
        .ok_or("ไม่มี Context")?
        .dyn_into()
        .map_err(|_| "แปลง Context ไม่สำเร็จ")?;

    let set_prop = |k: &str, v: &str| {
        let _ = js_sys::Reflect::set(&ctx, &JsValue::from_str(k), &JsValue::from_str(v));
    };

    // พื้นหลังเขียวมิ้นต์อ่อนสะอาดตา
    set_prop("fillStyle", "#f0fdfa");
    ctx.fill_rect(0.0, 0.0, 720.0, 860.0);

    // แถบหัวการ์ดเขียวมิ้นต์เข้ม
    set_prop("fillStyle", "#0d9488");
    ctx.fill_rect(40.0, 40.0, 640.0, 170.0);

    set_prop("fillStyle", "#ffffff");
    set_prop("font", "bold 42px 'IBM Plex Sans Thai', sans-serif");
    let _ = ctx.fill_text("หุ่นดี • บันทึกสุขภาพดีรายวัน", 76.0, 112.0);

    set_prop("fillStyle", "#ccfbf1");
    set_prop("font", "500 24px 'IBM Plex Sans Thai', sans-serif");
    let _ = ctx.fill_text(
        &format!("ความสำเร็จของคุณ {} • วันที่ {}", display_name, today_ymd_local()),
        76.0,
        162.0,
    );

    // กล่องขาวหลัก
    set_prop("fillStyle", "#ffffff");
    ctx.fill_rect(40.0, 235.0, 640.0, 540.0);

    set_prop("fillStyle", "#0f766e");
    set_prop("font", "bold 30px 'IBM Plex Sans Thai', sans-serif");
    let _ = ctx.fill_text(
        &format!("🔥 ดูแลตัวเองต่อเนื่อง {} วัน (โหมดไม่กดดัน)", streak_days),
        76.0,
        305.0,
    );

    let delta_label = if weight_delta_kg < -0.05 {
        format!("📉 แนวโน้มน้ำหนักเปลี่ยนแปลง: {:.2} กก. (ลดลงอย่างปลอดภัย)", weight_delta_kg)
    } else if weight_delta_kg > 0.05 {
        format!("⚖️ แนวโน้มน้ำหนักเปลี่ยนแปลง: +{:.2} กก.", weight_delta_kg)
    } else {
        "⚖️ แนวโน้มน้ำหนักคงที่สมดุลดี".to_string()
    };
    set_prop("fillStyle", "#0f172a");
    set_prop("font", "600 26px 'IBM Plex Sans Thai', sans-serif");
    let _ = ctx.fill_text(&delta_label, 76.0, 385.0);

    let _ = ctx.fill_text(
        &format!("🥗 พลังงานวันนี้: {} / {} แคลอรี่", today_cal, target_cal),
        76.0,
        460.0,
    );
    let _ = ctx.fill_text(
        &format!("💪 โปรตีนรักษากล้ามเนื้อ: {:.0} / {} กรัม", today_pro_g, target_pro_g),
        76.0,
        535.0,
    );
    let _ = ctx.fill_text(
        &format!("💧 ดื่มน้ำสะอาด: {} แก้ว", water_glasses),
        76.0,
        610.0,
    );

    set_prop("fillStyle", "#0d9488");
    set_prop("font", "500 22px 'IBM Plex Sans Thai', sans-serif");
    let _ = ctx.fill_text(
        "“กินอย่างพอดี สม่ำเสมอ ไม่ต้องอดอาหาร — โปรแกรมหุ่นดี”",
        76.0,
        710.0,
    );

    let png_url = canvas
        .to_data_url_with_type("image/png")
        .map_err(|_| "แปลงรูป PNG ไม่สำเร็จ")?;

    let a: web_sys::HtmlAnchorElement = doc
        .create_element("a")
        .map_err(|_| "สร้างลิงก์ดาวน์โหลดไม่สำเร็จ")?
        .dyn_into()
        .map_err(|_| "แปลงลิงก์ไม่สำเร็จ")?;
    a.set_href(&png_url);
    a.set_download(&format!("หุ่นดี-สรุปผล-{}.png", today_ymd_local()));
    a.click();
    Ok(())
}
