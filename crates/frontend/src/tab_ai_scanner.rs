use crate::browser_apis::{
    check_chrome_gemini_nano_status, detect_barcode_in_chrome, fetch_openfoodfacts_barcode,
    generate_client_id, load_personal_gemini_key, now_epoch_ms, read_and_resize_image_file,
    save_local_thumbnail, start_thai_voice_input, today_ymd_local, try_chrome_builtin_gemini,
    ProcessedImage,
};
use hoondee_shared::{
    lookup_by_barcode, parse_thai_meal_description, AiAnalysisRequest, AiAnalysisResponse,
    AnalyzedFoodItem, AppStateData, MealEntry, MealSlot,
};
use leptos::*;
use wasm_bindgen::JsCast;

#[component]
pub fn AiScannerTab(
    app_state: RwSignal<AppStateData>,
    active_tab: RwSignal<&'static str>,
    toast_msg: RwSignal<Option<String>>,
    trigger_cloud_sync: Callback<()>,
) -> impl IntoView {
    // โหมด: "plate_photo" | "nutrition_label" | "barcode" | "voice_text"
    let scan_mode = create_rw_signal("plate_photo");
    let meal_slot = create_rw_signal(MealSlot::Lunch);
    let extra_hint = create_rw_signal(String::new());
    let barcode_input = create_rw_signal(String::new());
    let is_analyzing = create_rw_signal(false);
    let is_listening = create_rw_signal(false);
    let nano_status = create_rw_signal("กำลังตรวจสอบความพร้อมของ Chrome Gemini Nano...".to_string());

    let processed_img: RwSignal<Option<ProcessedImage>> = create_rw_signal(None);
    let analysis_res: RwSignal<Option<AiAnalysisResponse>> = create_rw_signal(None);
    let item_multipliers: RwSignal<Vec<f64>> = create_rw_signal(Vec::new());

    // ตรวจสอบสถานะ Chrome Built-in Gemini Nano ทันทีที่เปิดหน้า
    spawn_local(async move {
        let st = check_chrome_gemini_nano_status().await;
        nano_status.set(st);
    });

    // ฟังก์ชันหลัก: ระบบ Hybrid (ข้อ 2 แบบ ก) — ลองคำนวณผ่าน Gemini Nano ในตัว Chrome ก่อน แล้วสลับ Cloud API / ตัวแปลภาษาไทยอัตโนมัติ
    let run_hybrid_analysis = move |img_opt: Option<ProcessedImage>, mode_str: String, text_str: String| {
        is_analyzing.set(true);
        spawn_local(async move {
            let canvas_ref = img_opt.as_ref().map(|p| &p.canvas);
            let hint_opt = if text_str.trim().is_empty() {
                None
            } else {
                Some(text_str.as_str())
            };

            // กรณีโหมดบาร์โค้ด: ลองอ่านบาร์โค้ดจากรูปผ่าน Chrome BarcodeDetector ก่อน
            if mode_str == "barcode" {
                let mut code = barcode_input.get_untracked().trim().to_string();
                if code.is_empty() {
                    if let Some(cvs) = canvas_ref {
                        if let Some(detected) = detect_barcode_in_chrome(cvs).await {
                            code = detected.clone();
                            barcode_input.set(detected);
                        }
                    }
                }
                if !code.is_empty() {
                    if let Some(local_item) = lookup_by_barcode(&code) {
                        let resp = AiAnalysisResponse {
                            meal_title: local_item.name_th.to_string(),
                            items: vec![AnalyzedFoodItem {
                                name: local_item.name_th.to_string(),
                                portion_unit: local_item.default_unit_th.to_string(),
                                portion_amount: 1.0,
                                calories: local_item.calories,
                                protein_g: local_item.protein_g,
                                carbs_g: local_item.carbs_g,
                                fat_g: local_item.fat_g,
                                sodium_mg: local_item.sodium_mg,
                                sugar_g: local_item.sugar_g,
                            }],
                            dietitian_tip: format!("พบสินค้าจากบาร์โค้ด {} ในคลังร้านสะดวกซื้อไทย!", code),
                            engine_used: "คลังบาร์โค้ดสินค้าไทยความเร็วสูง".to_string(),
                            confidence_pct: 99,
                        };
                        item_multipliers.set(vec![1.0]);
                        analysis_res.set(Some(resp));
                        is_analyzing.set(false);
                        return;
                    }
                    if let Ok(off_resp) = fetch_openfoodfacts_barcode(&code).await {
                        item_multipliers.set(vec![1.0; off_resp.items.len()]);
                        analysis_res.set(Some(off_resp));
                        is_analyzing.set(false);
                        return;
                    }
                }
            }

            // กรณีโหมดเสียงพูด/ข้อความภาษาไทย: ตรวจสอบด้วยคลังโภชนาการอาหารไทยความแม่นยำสูงควบคู่กับ Chrome Gemini Nano
            if mode_str == "voice_text" && img_opt.is_none() {
                let lex_resp = parse_thai_meal_description(&text_str);
                if let Ok(nano_resp) = try_chrome_builtin_gemini(None, &mode_str, hint_opt).await {
                    let chosen = if nano_resp.items.len() >= lex_resp.items.len() {
                        nano_resp
                    } else {
                        let mut upgraded = lex_resp;
                        upgraded.engine_used = "ไฮบริด Gemini Nano ในตัว Chrome + คลังโภชนาการอาหารไทย".to_string();
                        upgraded
                    };
                    let len = chosen.items.len();
                    item_multipliers.set(vec![1.0; len]);
                    analysis_res.set(Some(chosen));
                    is_analyzing.set(false);
                    return;
                }
                if lex_resp.items.len() > 1
                    || !text_str.trim().is_empty()
                        && lex_resp.items[0].name != text_str.trim()
                {
                    let len = lex_resp.items.len();
                    item_multipliers.set(vec![1.0; len]);
                    analysis_res.set(Some(lex_resp));
                    is_analyzing.set(false);
                    return;
                }
            }

            // ลำดับที่ 1 (แบบ ก): เรียก Gemini Nano ในตัวเบราว์เซอร์ Chrome โดยตรง (ฟรี 100%)
            if let Ok(nano_resp) = try_chrome_builtin_gemini(canvas_ref, &mode_str, hint_opt).await {
                let len = nano_resp.items.len();
                item_multipliers.set(vec![1.0; len]);
                analysis_res.set(Some(nano_resp));
                is_analyzing.set(false);
                return;
            }

            // ลำดับที่ 2 (แบบ ก Hybrid Fallback): ส่งไปยังเซิร์ฟเวอร์ Rust Axum (/api/analyze) เพื่อเชื่อม Gemini Cloud API
            let payload = AiAnalysisRequest {
                image_base64: img_opt.as_ref().map(|p| p.ai_data_url.clone()),
                mime_type: Some("image/jpeg".to_string()),
                text_prompt: if text_str.trim().is_empty() {
                    None
                } else {
                    Some(text_str.clone())
                },
                mode: mode_str.clone(),
            };

            let personal_key = load_personal_gemini_key();
            let mut req_builder = gloo_net::http::Request::post("/api/analyze")
                .header("Content-Type", "application/json");
            if !personal_key.is_empty() {
                req_builder = req_builder.header("x-gemini-api-key", &personal_key);
            }

            if let Ok(req_ready) = req_builder.json(&payload) {
                if let Ok(http_res) = req_ready.send().await {
                    if let Ok(parsed) = http_res.json::<AiAnalysisResponse>().await {
                        let len = parsed.items.len();
                        item_multipliers.set(vec![1.0; len]);
                        analysis_res.set(Some(parsed));
                        is_analyzing.set(false);
                        return;
                    }
                }
            }

            // ลำดับที่ 3 (กรณีออฟไลน์สมบูรณ์): ใช้ตัวแยกแยะโภชนาการภาษาไทยใน Rust WASM ทันที
            let offline_resp = parse_thai_meal_description(&text_str);
            let len = offline_resp.items.len();
            item_multipliers.set(vec![1.0; len]);
            analysis_res.set(Some(offline_resp));
            is_analyzing.set(false);
        });
    };

    let on_file_selected = move |ev: web_sys::Event| {
        let Some(target) = ev.target() else { return };
        let Ok(input) = target.dyn_into::<web_sys::HtmlInputElement>() else {
            return;
        };
        let Some(files) = input.files() else { return };
        let Some(file) = files.get(0) else { return };

        let mode_now = scan_mode.get_untracked().to_string();
        let hint_now = extra_hint.get_untracked();

        is_analyzing.set(true);
        spawn_local(async move {
            match read_and_resize_image_file(file).await {
                Ok(proc_img) => {
                    processed_img.set(Some(proc_img.clone()));
                    run_hybrid_analysis(Some(proc_img), mode_now, hint_now);
                }
                Err(e) => {
                    is_analyzing.set(false);
                    toast_msg.set(Some(e));
                }
            }
        });
    };

    let on_voice_click = move |_| {
        is_listening.set(true);
        start_thai_voice_input(
            move |transcript| {
                is_listening.set(false);
                if transcript.trim().is_empty() {
                    toast_msg.set(Some("ไม่ได้ยินเสียงพูด กรุณาลองพูดใหม่อีกครั้งครับ".to_string()));
                } else {
                    extra_hint.set(transcript.clone());
                    run_hybrid_analysis(None, "voice_text".to_string(), transcript);
                }
            },
            move |err_msg| {
                is_listening.set(false);
                toast_msg.set(Some(err_msg));
            },
        );
    };

    let save_analyzed_meal = move |_| {
        let Some(res) = analysis_res.get() else { return };
        let mults = item_multipliers.get();

        let mut total_cal = 0i32;
        let mut total_pro = 0.0f64;
        let mut total_carb = 0.0f64;
        let mut total_fat = 0.0f64;
        let mut total_sod = 0i32;
        let mut total_sug = 0.0f64;
        let mut final_items = Vec::new();

        for (idx, it) in res.items.iter().enumerate() {
            let m = *mults.get(idx).unwrap_or(&1.0);
            if m <= 0.01 {
                continue;
            }
            let c_cal = ((it.calories as f64) * m).round() as i32;
            let c_pro = ((it.protein_g * m) * 10.0).round() / 10.0;
            let c_carb = ((it.carbs_g * m) * 10.0).round() / 10.0;
            let c_fat = ((it.fat_g * m) * 10.0).round() / 10.0;
            let c_sod = ((it.sodium_mg as f64) * m).round() as i32;
            let c_sug = ((it.sugar_g * m) * 10.0).round() / 10.0;

            total_cal += c_cal;
            total_pro += c_pro;
            total_carb += c_carb;
            total_fat += c_fat;
            total_sod += c_sod;
            total_sug += c_sug;

            final_items.push(AnalyzedFoodItem {
                name: it.name.clone(),
                portion_unit: it.portion_unit.clone(),
                portion_amount: ((it.portion_amount * m) * 10.0).round() / 10.0,
                calories: c_cal,
                protein_g: c_pro,
                carbs_g: c_carb,
                fat_g: c_fat,
                sodium_mg: c_sod,
                sugar_g: c_sug,
            });
        }

        if final_items.is_empty() {
            toast_msg.set(Some("กรุณาเหลือรายการอาหารอย่างน้อย 1 รายการก่อนบันทึกครับ".to_string()));
            return;
        }

        let entry_id = generate_client_id("ai");
        if let Some(img) = processed_img.get() {
            // ข้อ 3.2: เก็บรูปขนาดย่อเฉพาะในเครื่อง ไม่ส่งไฟล์รูปขึ้น Supabase
            save_local_thumbnail(&entry_id, &img.thumb_data_url);
        }

        let portion_summary = format!("วิเคราะห์ {} รายการย่อย", final_items.len());
        let entry = MealEntry {
            client_entry_id: entry_id,
            logged_date: today_ymd_local(),
            meal_slot: meal_slot.get(),
            title: res.meal_title,
            portion_label: portion_summary,
            calories: total_cal,
            protein_g: (total_pro * 10.0).round() / 10.0,
            carbs_g: (total_carb * 10.0).round() / 10.0,
            fat_g: (total_fat * 10.0).round() / 10.0,
            sodium_mg: total_sod,
            sugar_g: (total_sug * 10.0).round() / 10.0,
            source_kind: scan_mode.get().to_string(),
            items_breakdown: final_items,
            created_epoch_ms: now_epoch_ms(),
        };

        app_state.update(|st| st.meals.insert(0, entry));
        toast_msg.set(Some("บันทึกผลวิเคราะห์อาหารลงสมุดวันนี้เรียบร้อยแล้ว!".to_string()));
        trigger_cloud_sync.call(());
        active_tab.set("dashboard");
    };

    view! {
        <div class="card">
            <div class="card-header">
                <div>
                    <h2 class="card-title">"📸 วิเคราะห์รูปถ่ายอาหาร ฉลากโภชนาการ & เสียงพูดด้วย Gemini"</h2>
                    <p class="card-subtitle">
                        "ระบบ Hybrid (แบบ ก): ประมวลผลผ่าน Gemini Nano ในตัว Chrome ก่อน และสลับโหมด Cloud อัตโนมัติบนมือถือ"
                    </p>
                </div>
                <span class="pill pill-mint">{move || nano_status.get()}</span>
            </div>

            // ปุ่มสลับ 4 โหมดอัจฉริยะ
            <div class="chip-row" style="margin-bottom:1rem;">
                <button
                    class=move || if scan_mode.get() == "plate_photo" { "chip selected" } else { "chip" }
                    on:click=move |_| scan_mode.set("plate_photo")
                >
                    "🍛 ถ่ายรูปจานอาหาร (แยกทุกเมนูในจาน)"
                </button>
                <button
                    class=move || if scan_mode.get() == "nutrition_label" { "chip selected" } else { "chip" }
                    on:click=move |_| scan_mode.set("nutrition_label")
                >
                    "🏷️ สแกนกรอบฉลากโภชนาการข้างซอง"
                </button>
                <button
                    class=move || if scan_mode.get() == "barcode" { "chip selected" } else { "chip" }
                    on:click=move |_| scan_mode.set("barcode")
                >
                    "🥫 สแกนบาร์โค้ดสินค้า (7-Eleven)"
                </button>
                <button
                    class=move || if scan_mode.get() == "voice_text" { "chip selected" } else { "chip" }
                    on:click=move |_| scan_mode.set("voice_text")
                >
                    "🎙️ สั่งบันทึกด้วยเสียงพูดภาษาไทย"
                </button>
            </div>

            // เลือกมื้อที่จะบันทึก
            <div style="margin-bottom:0.9rem;">
                <span class="field-label">"เลือกมื้ออาหาร:"</span>
                <div class="chip-row">
                    {MealSlot::all()
                        .into_iter()
                        .map(|slot| {
                            view! {
                                <button
                                    class=move || if meal_slot.get() == slot { "chip selected" } else { "chip" }
                                    on:click=move |_| meal_slot.set(slot)
                                >
                                    {slot.label_th()}
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
            </div>

            // ส่วนรับรูปถ่าย / บาร์โค้ด / เสียงพูด ตามโหมดที่เลือก
            {move || {
                let mode = scan_mode.get();
                if mode == "barcode" {
                    view! {
                        <div style="display:flex; flex-direction:column; gap:0.75rem; margin-bottom:0.9rem;">
                            <div>
                                <label class="field-label">"กรอกเลขบาร์โค้ด หรือถ่ายรูปบาร์โค้ดสินค้า:"</label>
                                <div style="display:flex; gap:0.5rem; flex-wrap:wrap;">
                                    <input
                                        type="text"
                                        class="input tabular"
                                        style="flex:1; min-width:200px;"
                                        placeholder="เช่น 8850123001012 หรือบาร์โค้ดข้างซอง..."
                                        prop:value=move || barcode_input.get()
                                        on:input=move |ev| barcode_input.set(event_target_value(&ev))
                                    />
                                    <button
                                        class="btn btn-primary"
                                        on:click=move |_| run_hybrid_analysis(None, "barcode".to_string(), String::new())
                                    >
                                        "ค้นหาบาร์โค้ด"
                                    </button>
                                </div>
                            </div>

                            <div>
                                <span class="field-label">"หรือกดทดสอบบาร์โค้ดสินค้ายอดนิยมใน 7-Eleven:"</span>
                                <div class="chip-row">
                                    {[
                                        ("8850123001012", "อกไก่นุ่ม 7-11"),
                                        ("8850123001029", "ไข่ต้มยางมะตูม 2 ฟอง"),
                                        ("8850123001036", "นมไฮโปรตีนไม่เติมน้ำตาล"),
                                        ("8850123001043", "น้ำเต้าหู้ไม่หวาน"),
                                    ]
                                    .into_iter()
                                    .map(|(code, label)| {
                                        view! {
                                            <button
                                                class="chip"
                                                on:click=move |_| {
                                                    barcode_input.set(code.to_string());
                                                    run_hybrid_analysis(None, "barcode".to_string(), String::new());
                                                }
                                            >
                                                {format!("{} ({})", label, code)}
                                            </button>
                                        }
                                    })
                                    .collect_view()}
                                </div>
                            </div>

                            <div class="upload-zone">
                                <div style="font-weight:700; margin-bottom:0.55rem;">"📷 หรือถ่ายรูปบาร์โค้ดจากกล้องโดยตรง"</div>
                                <label class="btn btn-soft" style="cursor:pointer;">
                                    "📸 เปิดกล้อง / เลือกรูปบาร์โค้ดสินค้า"
                                    <input type="file" accept="image/*" capture="environment" style="display:none;" on:change=on_file_selected />
                                </label>
                            </div>
                        </div>
                    }.into_view()
                } else if mode == "voice_text" {
                    view! {
                        <div style="display:flex; flex-direction:column; gap:0.75rem; margin-bottom:0.9rem;">
                            <div class="upload-zone">
                                <div style="font-size:1.02rem; font-weight:700; color:var(--mint-700); margin-bottom:0.35rem;">
                                    "🎙️ พูดเมนูอาหารที่ทานด้วยภาษาไทยธรรมชาติ"
                                </div>
                                <p style="font-size:0.83rem; color:var(--ink-500); margin:0 0 0.75rem;">
                                    "ตัวอย่าง: “เที่ยงนี้กินข้าวกะเพราไก่ผัดน้ำ ข้าว 1 ทัพพี กับไข่ต้ม 2 ฟอง และอเมริกาโน่ไม่หวาน”"
                                </p>
                                <button
                                    class="btn btn-primary"
                                    disabled=move || is_listening.get()
                                    on:click=on_voice_click
                                >
                                    {move || if is_listening.get() {
                                        "🔴 กำลังฟังเสียงภาษาไทย... พูดได้เลยครับ"
                                    } else {
                                        "🎙️ กดเพื่อเริ่มพูดผ่านไมโครโฟน Chrome"
                                    }}
                                </button>
                            </div>

                            <div>
                                <label class="field-label">"หรือพิมพ์บอกรายการอาหารให้วิเคราะห์ทั้งหมด:"</label>
                                <div style="display:flex; gap:0.5rem; flex-wrap:wrap;">
                                    <input
                                        type="text"
                                        class="input"
                                        style="flex:1; min-width:220px;"
                                        placeholder="เช่น ส้มตำไทย อกไก่ย่าง กับข้าวเหนียว 1 ทัพพี..."
                                        prop:value=move || extra_hint.get()
                                        on:input=move |ev| extra_hint.set(event_target_value(&ev))
                                    />
                                    <button
                                        class="btn btn-primary"
                                        on:click=move |_| {
                                            let txt = extra_hint.get();
                                            run_hybrid_analysis(None, "voice_text".to_string(), txt);
                                        }
                                    >
                                        "ให้ AI วิเคราะห์ข้อความ"
                                    </button>
                                </div>
                            </div>
                        </div>
                    }.into_view()
                } else {
                    let title_txt = if mode == "nutrition_label" {
                        "🏷️ ถ่ายรูป หรือ เลือกรูป 'กรอบข้อมูลโภชนาการข้างซอง'"
                    } else {
                        "📸 ถ่ายรูปจากกล้อง หรือ ส่งรูปถ่ายจานอาหารเพื่อให้ Gemini วิเคราะห์ทุกอย่างในจาน"
                    };
                    view! {
                        <div style="display:flex; flex-direction:column; gap:0.75rem; margin-bottom:0.9rem;">
                            <div>
                                <label class="field-label">"รายละเอียดเพิ่มเติมบอก AI (ไม่บังคับ):"</label>
                                <input
                                    type="text"
                                    class="input"
                                    placeholder="เช่น สั่งผัดน้ำไม่ใช้น้ำมัน, ทานข้าวแค่ครึ่งจาน, น้ำสลัดแยก..."
                                    prop:value=move || extra_hint.get()
                                    on:input=move |ev| extra_hint.set(event_target_value(&ev))
                                />
                            </div>

                            <div class="upload-zone">
                                <div style="font-size:0.98rem; font-weight:700; color:var(--mint-700); margin-bottom:0.35rem;">
                                    {title_txt}
                                </div>
                                <p style="font-size:0.81rem; color:var(--ink-500); margin:0 0 0.75rem;">
                                    "บนมือถือจะเปิดกล้องถ่ายรูปได้ทันที บนคอมพิวเตอร์เลือกรูปอาหารจากเครื่องได้เลย (Rust ย่อภาพอัตโนมัติ)"
                                </p>
                                <label class="btn btn-primary" style="cursor:pointer;">
                                    "📸 กดถ่ายรูปจากกล้อง / เลือกรูปอาหารจากเครื่อง"
                                    <input
                                        type="file"
                                        accept="image/*"
                                        capture="environment"
                                        style="display:none;"
                                        on:change=on_file_selected
                                    />
                                </label>

                                {move || {
                                    if let Some(img) = processed_img.get() {
                                        view! {
                                            <div style="margin-top:0.85rem; display:flex; flex-direction:column; align-items:center; gap:0.5rem;">
                                                <img src=img.ai_data_url.clone() alt="ตัวอย่างรูปอาหาร" class="preview-img" />
                                                <button
                                                    class="btn btn-soft btn-sm"
                                                    on:click=move |_| {
                                                        run_hybrid_analysis(
                                                            processed_img.get(),
                                                            scan_mode.get().to_string(),
                                                            extra_hint.get(),
                                                        );
                                                    }
                                                >
                                                    "🔄 วิเคราะห์รูปนี้อีกครั้งพร้อมคำอธิบายเพิ่มเติม"
                                                </button>
                                            </div>
                                        }.into_view()
                                    } else {
                                        view! { <></> }.into_view()
                                    }
                                }}
                            </div>
                        </div>
                    }.into_view()
                }
            }}

            {move || {
                if is_analyzing.get() {
                    view! {
                        <div class="tip-banner" style="text-align:center; font-weight:600;">
                            "⏳ กำลังวิเคราะห์องค์ประกอบอาหารทั้งหมดและคำนวณสารอาหารตามหลักนักกำหนดอาหาร..."
                        </div>
                    }.into_view()
                } else {
                    view! { <></> }.into_view()
                }
            }}
        </div>

        // ผลลัพธ์การวิเคราะห์แยกองค์ประกอบทั้งจาน + ปุ่มปรับสัดส่วนก่อนบันทึก
        {move || {
            let Some(res) = analysis_res.get() else {
                return view! { <></> }.into_view();
            };
            let mults = item_multipliers.get();

            let mut sum_cal = 0i32;
            let mut sum_pro = 0.0f64;
            let mut sum_carb = 0.0f64;
            let mut sum_fat = 0.0f64;
            let mut sum_sod = 0i32;
            let mut sum_sug = 0.0f64;

            for (i, it) in res.items.iter().enumerate() {
                let m = *mults.get(i).unwrap_or(&1.0);
                sum_cal += ((it.calories as f64) * m).round() as i32;
                sum_pro += it.protein_g * m;
                sum_carb += it.carbs_g * m;
                sum_fat += it.fat_g * m;
                sum_sod += ((it.sodium_mg as f64) * m).round() as i32;
                sum_sug += it.sugar_g * m;
            }

            view! {
                <div class="card card-mint-tint">
                    <div class="card-header">
                        <div>
                            <h3 class="card-title">{format!("✅ ผลวิเคราะห์: {}", res.meal_title)}</h3>
                            <p class="card-subtitle">
                                {format!("ประมวลผลโดย: {} • ความมั่นใจ {}%", res.engine_used, res.confidence_pct)}
                            </p>
                        </div>
                        <span class="pill pill-mint tabular" style="font-size:0.88rem;">
                            {format!("รวมทั้งจาน {} แคลอรี่ • โปรตีน {:.0} กรัม", sum_cal, sum_pro)}
                        </span>
                    </div>

                    <div style="display:flex; flex-direction:column; gap:0.55rem; margin-bottom:0.85rem;">
                        {res.items
                            .into_iter()
                            .enumerate()
                            .map(|(idx, item)| {
                                let m = *mults.get(idx).unwrap_or(&1.0);
                                let disp_amt = ((item.portion_amount * m) * 10.0).round() / 10.0;
                                let disp_cal = ((item.calories as f64) * m).round() as i32;
                                let disp_pro = item.protein_g * m;
                                let disp_carb = item.carbs_g * m;
                                let disp_fat = item.fat_g * m;
                                let disp_sod = ((item.sodium_mg as f64) * m).round() as i32;

                                view! {
                                    <div class="meal-row" style="background:#ffffff;">
                                        <div>
                                            <div style="font-weight:700; font-size:0.92rem;">
                                                {format!("{}. {}", idx + 1, item.name)}
                                            </div>
                                            <div class="tabular" style="font-size:0.8rem; color:var(--ink-500);">
                                                {format!(
                                                    "{:.1} {} • {} แคล • โปรตีน {:.1}g • คาร์บ {:.1}g • ไขมัน {:.1}g • โซเดียม {} มก.",
                                                    disp_amt, item.portion_unit, disp_cal, disp_pro, disp_carb, disp_fat, disp_sod
                                                )}
                                            </div>
                                        </div>

                                        <div style="display:flex; align-items:center; gap:0.35rem;">
                                            <button
                                                class="btn btn-outline btn-sm"
                                                on:click=move |_| {
                                                    item_multipliers.update(|v| {
                                                        if let Some(slot) = v.get_mut(idx) {
                                                            *slot = (*slot - 0.5).max(0.0);
                                                        }
                                                    });
                                                }
                                            >
                                                "-"
                                            </button>
                                            <span class="tabular" style="font-size:0.82rem; font-weight:700; min-width:46px; text-align:center;">
                                                {if m <= 0.01 { "ไม่ทาน".to_string() } else { format!("{:.1}x", m) }}
                                            </span>
                                            <button
                                                class="btn btn-outline btn-sm"
                                                on:click=move |_| {
                                                    item_multipliers.update(|v| {
                                                        if let Some(slot) = v.get_mut(idx) {
                                                            *slot = (*slot + 0.5).min(4.0);
                                                        }
                                                    });
                                                }
                                            >
                                                "+"
                                            </button>
                                        </div>
                                    </div>
                                }
                            })
                            .collect_view()}
                    </div>

                    <div class="tip-banner" style="margin-bottom:0.85rem;">
                        {format!("💡 คำแนะนำนักกำหนดอาหาร: {}", res.dietitian_tip)}
                    </div>

                    <div style="display:flex; align-items:center; justify-content:space-between; gap:0.75rem; flex-wrap:wrap;">
                        <div class="tabular" style="font-size:0.83rem; color:var(--ink-700); font-weight:600;">
                            {format!(
                                "รวมสารอาหารทั้งมื้อ: โปรตีน {:.1}g • คาร์โบไฮเดรต {:.1}g • ไขมัน {:.1}g • น้ำตาล {:.1}g • โซเดียม {} มก.",
                                sum_pro, sum_carb, sum_fat, sum_sug, sum_sod
                            )}
                        </div>
                        <button class="btn btn-primary" on:click=save_analyzed_meal>
                            "✓ บันทึกมื้อนี้ลงสมุดวันนี้"
                        </button>
                    </div>
                </div>
            }.into_view()
        }}
    }
}
