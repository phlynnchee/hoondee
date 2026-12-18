use crate::browser_apis::{save_auth_session, today_ymd_local, AuthSession};
use hoondee_shared::{
    ActivityLevel, AppStateData, DailyMetric, FavoriteMeal, Gender, IfProtocol, MealEntry,
    MealSlot,
};
use serde_json::{json, Value};

pub const FALLBACK_SUPABASE_URL: &str = "https://trjuctnskzxyxirfwnbm.supabase.co";
pub const FALLBACK_SUPABASE_ANON_KEY: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJzdXBhYmFzZSIsInJlZiI6InRyanVjdG5za3p4eXhpcmZ3bmJtIiwicm9sZSI6ImFub24iLCJpYXQiOjE3OTc0Mjg0MjgsImV4cCI6MjExMzAwNDQyOH0.QgTtgNSmvpXC6BKUWieUeNrt4ZDuGKFZANprc5511dA";

pub async fn supabase_sign_up(
    supabase_url: &str,
    anon_key: &str,
    email: &str,
    password: &str,
) -> Result<AuthSession, String> {
    let url = format!("{}/auth/v1/signup", supabase_url.trim_end_matches('/'));
    let resp = gloo_net::http::Request::post(&url)
        .header("apikey", anon_key)
        .header("Content-Type", "application/json")
        .json(&json!({ "email": email.trim(), "password": password }))
        .map_err(|_| "เตรียมข้อมูลสมัครสมาชิกไม่สำเร็จ".to_string())?
        .send()
        .await
        .map_err(|_| "เชื่อมต่อ Supabase Auth ไม่สำเร็จ".to_string())?;

    let status = resp.status();
    let body: Value = resp
        .json()
        .await
        .map_err(|_| "อ่านคำตอบจากระบบสมาชิกไม่สำเร็จ".to_string())?;

    if status >= 400 {
        let msg = body["msg"]
            .as_str()
            .or_else(|| body["error_description"].as_str())
            .or_else(|| body["message"].as_str())
            .unwrap_or("อีเมลหรือรหัสผ่านไม่ถูกต้อง (รหัสผ่านต้องอย่างน้อย 6 ตัวอักษร)");
        return Err(format!("สมัครสมาชิกไม่สำเร็จ: {}", msg));
    }

    extract_session_from_auth_json(&body, email).or_else(|_| {
        // กรณีต้องล็อกอินซ้ำทันทีหลังสร้างบัญชี
        Err("สร้างบัญชีสำเร็จ! กรุณากดปุ่ม 'เข้าสู่ระบบ' เพื่อเริ่มซิงก์ข้อมูล".to_string())
    })
}

pub async fn supabase_sign_in(
    supabase_url: &str,
    anon_key: &str,
    email: &str,
    password: &str,
) -> Result<AuthSession, String> {
    let url = format!(
        "{}/auth/v1/token?grant_type=password",
        supabase_url.trim_end_matches('/')
    );
    let resp = gloo_net::http::Request::post(&url)
        .header("apikey", anon_key)
        .header("Content-Type", "application/json")
        .json(&json!({ "email": email.trim(), "password": password }))
        .map_err(|_| "เตรียมข้อมูลเข้าสู่ระบบไม่สำเร็จ".to_string())?
        .send()
        .await
        .map_err(|_| "เชื่อมต่อ Supabase Auth ไม่สำเร็จ".to_string())?;

    let status = resp.status();
    let body: Value = resp
        .json()
        .await
        .map_err(|_| "อ่านข้อมูลเซสชันไม่สำเร็จ".to_string())?;

    if status >= 400 {
        let msg = body["error_description"]
            .as_str()
            .or_else(|| body["msg"].as_str())
            .unwrap_or("อีเมลหรือรหัสผ่านไม่ถูกต้อง");
        return Err(format!("เข้าสู่ระบบไม่สำเร็จ: {}", msg));
    }

    extract_session_from_auth_json(&body, email)
}

fn extract_session_from_auth_json(body: &Value, fallback_email: &str) -> Result<AuthSession, String> {
    let access_token = body["access_token"]
        .as_str()
        .ok_or_else(|| "ยังไม่ได้รับโทเค็นเข้าสู่ระบบ".to_string())?
        .to_string();
    let refresh_token = body["refresh_token"].as_str().unwrap_or("").to_string();
    let user_id = body["user"]["id"]
        .as_str()
        .ok_or_else(|| "ไม่พบรหัสผู้ใช้".to_string())?
        .to_string();
    let email = body["user"]["email"]
        .as_str()
        .unwrap_or(fallback_email)
        .to_string();

    Ok(AuthSession {
        access_token,
        refresh_token,
        user_id,
        email,
    })
}

pub async fn refresh_supabase_session(
    supabase_url: &str,
    anon_key: &str,
    refresh_token: &str,
    fallback_email: &str,
) -> Result<AuthSession, String> {
    if refresh_token.trim().is_empty() {
        return Err("เซสชันหมดอายุ กรุณาเข้าสู่ระบบใหม่อีกครั้งครับ".to_string());
    }
    let url = format!(
        "{}/auth/v1/token?grant_type=refresh_token",
        supabase_url.trim_end_matches('/')
    );
    let resp = gloo_net::http::Request::post(&url)
        .header("apikey", anon_key)
        .header("Content-Type", "application/json")
        .json(&json!({ "refresh_token": refresh_token }))
        .map_err(|_| "เตรียมข้อมูลต่ออายุเซสชันไม่สำเร็จ".to_string())?
        .send()
        .await
        .map_err(|_| "เชื่อมต่อระบบต่ออายุเซสชันไม่สำเร็จ".to_string())?;

    if resp.status() >= 400 {
        return Err("เซสชันหมดอายุ กรุณาเข้าสู่ระบบใหม่อีกครั้งครับ".to_string());
    }
    let body: Value = resp
        .json()
        .await
        .map_err(|_| "อ่านโทเค็นใหม่ไม่สำเร็จ".to_string())?;
    let new_sess = extract_session_from_auth_json(&body, fallback_email)?;
    save_auth_session(Some(&new_sess));
    Ok(new_sess)
}

/// โอนย้ายข้อมูลจากโหมดทดลองใช้ (Guest Mode) ขึ้น Supabase Cloud และดึงข้อมูลจากเครื่องอื่นมารวมกันโดยไม่สูญหาย (พร้อมต่ออายุโทเค็นอัตโนมัติ)
pub async fn sync_state_with_supabase(
    supabase_url: &str,
    anon_key: &str,
    session: &AuthSession,
    local_state: &AppStateData,
) -> Result<(AppStateData, Option<AuthSession>), String> {
    let base = supabase_url.trim_end_matches('/');
    let mut active_sess = session.clone();
    let mut refreshed_opt: Option<AuthSession> = None;

    // ตรวจสอบโทเค็นด้วยคำขอแรก หากได้ 401 ให้ต่ออายุด้วย refresh_token อัตโนมัติทันที
    let check_resp = gloo_net::http::Request::get(&format!(
        "{}/rest/v1/hoondee_profiles?select=user_id&limit=1",
        base
    ))
    .header("apikey", anon_key)
    .header("Authorization", &format!("Bearer {}", active_sess.access_token))
    .send()
    .await
    .map_err(|_| "เชื่อมต่อ Supabase Cloud ไม่สำเร็จ".to_string())?;

    if check_resp.status() == 401 {
        let renewed = refresh_supabase_session(
            supabase_url,
            anon_key,
            &active_sess.refresh_token,
            &active_sess.email,
        )
        .await?;
        active_sess = renewed.clone();
        refreshed_opt = Some(renewed);
    }

    let auth_bearer = format!("Bearer {}", active_sess.access_token);
    let session = &active_sess;

    // 1. Upsert โปรไฟล์ร่างกายและเป้าหมาย (ถ้าเคยตั้งค่าในเครื่องแล้ว)
    if local_state.profile.onboarded {
        let p = &local_state.profile;
        let profile_payload = json!({
            "user_id": session.user_id,
            "display_name": p.display_name,
            "gender": p.gender.as_db_str(),
            "age_years": p.age_years,
            "height_cm": p.height_cm,
            "start_weight_kg": p.start_weight_kg,
            "current_weight_kg": p.current_weight_kg,
            "target_weight_kg": p.target_weight_kg,
            "waist_cm": p.waist_cm,
            "activity_level": p.activity_level.as_db_str(),
            "daily_calorie_target": p.daily_calorie_target,
            "protein_target_g": p.protein_target_g,
            "carbs_target_g": p.carbs_target_g,
            "fat_target_g": p.fat_target_g,
            "water_target_glasses": p.water_target_glasses,
            "if_protocol": p.if_protocol.code(),
            "if_enabled": p.if_enabled,
            "streak_freeze_left": p.streak_freeze_left,
        });

        let res = gloo_net::http::Request::post(&format!(
            "{}/rest/v1/hoondee_profiles?on_conflict=user_id",
            base
        ))
        .header("apikey", anon_key)
        .header("Authorization", &auth_bearer)
        .header("Content-Type", "application/json")
        .header("Prefer", "resolution=merge-duplicates,return=minimal")
        .json(&profile_payload)
        .map_err(|_| "เตรียมข้อมูลโปรไฟล์ไม่สำเร็จ".to_string())?
        .send()
        .await
        .map_err(|_| "ซิงก์โปรไฟล์ขึ้นคลาวด์ไม่สำเร็จ".to_string())?;

        if res.status() >= 400 {
            return Err(format!("ซิงก์โปรไฟล์ไม่สำเร็จ (รหัส {})", res.status()));
        }
    }

    // 2. Upsert รายการมื้ออาหารทั้งหมด (ไม่ส่งไฟล์รูปภาพตามข้อตกลง 3.2)
    if !local_state.meals.is_empty() {
        let meal_rows: Vec<Value> = local_state
            .meals
            .iter()
            .map(|m| {
                json!({
                    "user_id": session.user_id,
                    "client_entry_id": m.client_entry_id,
                    "logged_date": m.logged_date,
                    "meal_slot": m.meal_slot.as_db_str(),
                    "title": m.title,
                    "portion_label": m.portion_label,
                    "calories": m.calories,
                    "protein_g": m.protein_g,
                    "carbs_g": m.carbs_g,
                    "fat_g": m.fat_g,
                    "sodium_mg": m.sodium_mg,
                    "sugar_g": m.sugar_g,
                    "source_kind": m.source_kind,
                    "items_breakdown": m.items_breakdown,
                })
            })
            .collect();

        let _ = gloo_net::http::Request::post(&format!(
            "{}/rest/v1/hoondee_meal_entries?on_conflict=user_id,client_entry_id",
            base
        ))
        .header("apikey", anon_key)
        .header("Authorization", &auth_bearer)
        .header("Content-Type", "application/json")
        .header("Prefer", "resolution=merge-duplicates,return=minimal")
        .json(&meal_rows)
        .map_err(|_| "เตรียมข้อมูลมื้ออาหารไม่สำเร็จ".to_string())?
        .send()
        .await;
    }

    // 3. Upsert ข้อมูลน้ำดื่ม น้ำหนัก รอบเอวรายวัน
    if !local_state.metrics.is_empty() {
        let metric_rows: Vec<Value> = local_state
            .metrics
            .iter()
            .map(|d| {
                json!({
                    "user_id": session.user_id,
                    "metric_date": d.metric_date,
                    "water_glasses": d.water_glasses,
                    "weight_kg": d.weight_kg,
                    "waist_cm": d.waist_cm,
                    "clothes_fit": d.clothes_fit,
                    "hunger_level": d.hunger_level,
                    "mood_note": d.mood_note,
                    "fasting_hours": d.fasting_hours,
                })
            })
            .collect();

        let _ = gloo_net::http::Request::post(&format!(
            "{}/rest/v1/hoondee_daily_metrics?on_conflict=user_id,metric_date",
            base
        ))
        .header("apikey", anon_key)
        .header("Authorization", &auth_bearer)
        .header("Content-Type", "application/json")
        .header("Prefer", "resolution=merge-duplicates,return=minimal")
        .json(&metric_rows)
        .map_err(|_| "เตรียมข้อมูลสุขภาพรายวันไม่สำเร็จ".to_string())?
        .send()
        .await;
    }

    // 4. Upsert มื้อประจำ 1-Tap Favorites
    if !local_state.favorites.is_empty() {
        let fav_rows: Vec<Value> = local_state
            .favorites
            .iter()
            .map(|f| {
                json!({
                    "user_id": session.user_id,
                    "client_fav_id": f.client_fav_id,
                    "title": f.title,
                    "portion_label": f.portion_label,
                    "calories": f.calories,
                    "protein_g": f.protein_g,
                    "carbs_g": f.carbs_g,
                    "fat_g": f.fat_g,
                    "sodium_mg": f.sodium_mg,
                    "sugar_g": f.sugar_g,
                })
            })
            .collect();

        let _ = gloo_net::http::Request::post(&format!(
            "{}/rest/v1/hoondee_meal_favorites?on_conflict=user_id,client_fav_id",
            base
        ))
        .header("apikey", anon_key)
        .header("Authorization", &auth_bearer)
        .header("Content-Type", "application/json")
        .header("Prefer", "resolution=merge-duplicates,return=minimal")
        .json(&fav_rows)
        .map_err(|_| "เตรียมข้อมูลมื้อประจำไม่สำเร็จ".to_string())?
        .send()
        .await;
    }

    // 5. ดึงข้อมูลล่าสุดทั้งหมดจาก Cloud กลับมารวมในเครื่อง
    let mut merged = local_state.clone();

    if let Ok(resp) = gloo_net::http::Request::get(&format!(
        "{}/rest/v1/hoondee_profiles?select=*&limit=1",
        base
    ))
    .header("apikey", anon_key)
    .header("Authorization", &auth_bearer)
    .send()
    .await
    {
        if let Ok(arr) = resp.json::<Vec<Value>>().await {
            if let Some(row) = arr.first() {
                merged.profile.display_name = row["display_name"]
                    .as_str()
                    .unwrap_or(&merged.profile.display_name)
                    .to_string();
                merged.profile.gender = Gender::from_db_str(row["gender"].as_str().unwrap_or("female"));
                merged.profile.age_years = row["age_years"].as_u64().unwrap_or(30) as u8;
                merged.profile.height_cm = as_f64(&row["height_cm"]).unwrap_or(162.0);
                merged.profile.start_weight_kg = as_f64(&row["start_weight_kg"]).unwrap_or(65.0);
                merged.profile.current_weight_kg = as_f64(&row["current_weight_kg"]).unwrap_or(65.0);
                merged.profile.target_weight_kg = as_f64(&row["target_weight_kg"]).unwrap_or(56.0);
                merged.profile.waist_cm = as_f64(&row["waist_cm"]);
                merged.profile.activity_level =
                    ActivityLevel::from_db_str(row["activity_level"].as_str().unwrap_or("light"));
                merged.profile.daily_calorie_target =
                    row["daily_calorie_target"].as_i64().unwrap_or(1372) as i32;
                merged.profile.protein_target_g =
                    row["protein_target_g"].as_i64().unwrap_or(95) as i32;
                merged.profile.carbs_target_g =
                    row["carbs_target_g"].as_i64().unwrap_or(155) as i32;
                merged.profile.fat_target_g = row["fat_target_g"].as_i64().unwrap_or(48) as i32;
                merged.profile.water_target_glasses =
                    row["water_target_glasses"].as_u64().unwrap_or(8) as u8;
                merged.profile.if_protocol =
                    IfProtocol::from_code(row["if_protocol"].as_str().unwrap_or("16:8"));
                merged.profile.if_enabled = row["if_enabled"].as_bool().unwrap_or(true);
                merged.profile.onboarded = true;
            }
        }
    }

    if let Ok(resp) = gloo_net::http::Request::get(&format!(
        "{}/rest/v1/hoondee_meal_entries?select=*&order=logged_date.desc,created_at.desc&limit=400",
        base
    ))
    .header("apikey", anon_key)
    .header("Authorization", &auth_bearer)
    .send()
    .await
    {
        if let Ok(arr) = resp.json::<Vec<Value>>().await {
            let mut cloud_meals = Vec::new();
            for r in arr {
                let cid = r["client_entry_id"].as_str().unwrap_or("").to_string();
                if cid.is_empty() {
                    continue;
                }
                let breakdown = serde_json::from_value(r["items_breakdown"].clone()).unwrap_or_default();
                cloud_meals.push(MealEntry {
                    client_entry_id: cid,
                    logged_date: r["logged_date"].as_str().unwrap_or(&today_ymd_local()).to_string(),
                    meal_slot: MealSlot::from_db_str(r["meal_slot"].as_str().unwrap_or("lunch")),
                    title: r["title"].as_str().unwrap_or("รายการอาหาร").to_string(),
                    portion_label: r["portion_label"].as_str().unwrap_or("").to_string(),
                    calories: r["calories"].as_i64().unwrap_or(0) as i32,
                    protein_g: as_f64(&r["protein_g"]).unwrap_or(0.0),
                    carbs_g: as_f64(&r["carbs_g"]).unwrap_or(0.0),
                    fat_g: as_f64(&r["fat_g"]).unwrap_or(0.0),
                    sodium_mg: r["sodium_mg"].as_i64().unwrap_or(0) as i32,
                    sugar_g: as_f64(&r["sugar_g"]).unwrap_or(0.0),
                    source_kind: r["source_kind"].as_str().unwrap_or("cloud").to_string(),
                    items_breakdown: breakdown,
                    created_epoch_ms: js_sys::Date::now(),
                });
            }
            if !cloud_meals.is_empty() {
                for local_m in &local_state.meals {
                    if !cloud_meals
                        .iter()
                        .any(|cm| cm.client_entry_id == local_m.client_entry_id)
                    {
                        cloud_meals.push(local_m.clone());
                    }
                }
                merged.meals = cloud_meals;
            }
        }
    }

    if let Ok(resp) = gloo_net::http::Request::get(&format!(
        "{}/rest/v1/hoondee_daily_metrics?select=*&order=metric_date.asc&limit=365",
        base
    ))
    .header("apikey", anon_key)
    .header("Authorization", &auth_bearer)
    .send()
    .await
    {
        if let Ok(arr) = resp.json::<Vec<Value>>().await {
            let mut cloud_metrics = Vec::new();
            for r in arr {
                if let Some(md) = r["metric_date"].as_str() {
                    cloud_metrics.push(DailyMetric {
                        metric_date: md.to_string(),
                        water_glasses: r["water_glasses"].as_u64().unwrap_or(0) as u8,
                        weight_kg: as_f64(&r["weight_kg"]),
                        waist_cm: as_f64(&r["waist_cm"]),
                        clothes_fit: r["clothes_fit"].as_str().map(|s| s.to_string()),
                        hunger_level: r["hunger_level"].as_u64().map(|n| n as u8),
                        mood_note: r["mood_note"].as_str().map(|s| s.to_string()),
                        fasting_hours: as_f64(&r["fasting_hours"]),
                    });
                }
            }
            if !cloud_metrics.is_empty() {
                for local_d in &local_state.metrics {
                    if !cloud_metrics
                        .iter()
                        .any(|cd| cd.metric_date == local_d.metric_date)
                    {
                        cloud_metrics.push(local_d.clone());
                    }
                }
                cloud_metrics.sort_by(|a, b| a.metric_date.cmp(&b.metric_date));
                merged.metrics = cloud_metrics;
            }
        }
    }

    if let Ok(resp) = gloo_net::http::Request::get(&format!(
        "{}/rest/v1/hoondee_meal_favorites?select=*&order=created_at.desc&limit=50",
        base
    ))
    .header("apikey", anon_key)
    .header("Authorization", &auth_bearer)
    .send()
    .await
    {
        if let Ok(arr) = resp.json::<Vec<Value>>().await {
            let mut cloud_favs = Vec::new();
            for r in arr {
                let fid = r["client_fav_id"].as_str().unwrap_or("").to_string();
                if fid.is_empty() {
                    continue;
                }
                cloud_favs.push(FavoriteMeal {
                    client_fav_id: fid,
                    title: r["title"].as_str().unwrap_or("มื้อประจำ").to_string(),
                    portion_label: r["portion_label"].as_str().unwrap_or("").to_string(),
                    calories: r["calories"].as_i64().unwrap_or(0) as i32,
                    protein_g: as_f64(&r["protein_g"]).unwrap_or(0.0),
                    carbs_g: as_f64(&r["carbs_g"]).unwrap_or(0.0),
                    fat_g: as_f64(&r["fat_g"]).unwrap_or(0.0),
                    sodium_mg: r["sodium_mg"].as_i64().unwrap_or(0) as i32,
                    sugar_g: as_f64(&r["sugar_g"]).unwrap_or(0.0),
                });
            }
            if !cloud_favs.is_empty() {
                for local_f in &local_state.favorites {
                    if !cloud_favs
                        .iter()
                        .any(|cf| cf.client_fav_id == local_f.client_fav_id)
                    {
                        cloud_favs.push(local_f.clone());
                    }
                }
                merged.favorites = cloud_favs;
            }
        }
    }

    merged.last_synced_at = Some(today_ymd_local());
    Ok((merged, refreshed_opt))
}

pub async fn delete_favorite_on_supabase(
    supabase_url: &str,
    anon_key: &str,
    session: &AuthSession,
    client_fav_id: &str,
) {
    let url = format!(
        "{}/rest/v1/hoondee_meal_favorites?client_fav_id=eq.{}",
        supabase_url.trim_end_matches('/'),
        client_fav_id
    );
    let _ = gloo_net::http::Request::delete(&url)
        .header("apikey", anon_key)
        .header("Authorization", &format!("Bearer {}", session.access_token))
        .send()
        .await;
}

pub async fn delete_meal_on_supabase(
    supabase_url: &str,
    anon_key: &str,
    session: &AuthSession,
    client_entry_id: &str,
) {
    let url = format!(
        "{}/rest/v1/hoondee_meal_entries?client_entry_id=eq.{}",
        supabase_url.trim_end_matches('/'),
        client_entry_id
    );
    let _ = gloo_net::http::Request::delete(&url)
        .header("apikey", anon_key)
        .header("Authorization", &format!("Bearer {}", session.access_token))
        .send()
        .await;
}

fn as_f64(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
}
