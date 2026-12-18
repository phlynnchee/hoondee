use crate::browser_apis::{
    download_mint_progress_card, generate_client_id, load_local_thumbnails,
    load_personal_gemini_key, now_epoch_ms, today_ymd_local, try_chrome_builtin_meal_suggestions,
};
use hoondee_shared::{
    compute_ewma_weight_trend, compute_gentle_streak, daily_dietitian_tips,
    recommend_next_meals_filtered, AiMealSuggestRequest, AiMealSuggestResponse, AppStateData,
    DailyMetric, FavoriteMeal, IfProtocol, MealEntry, MealSlot, NextMealSuggestion,
};
use leptos::*;

#[component]
pub fn DashboardTab(
    app_state: RwSignal<AppStateData>,
    active_tab: RwSignal<&'static str>,
    toast_msg: RwSignal<Option<String>>,
    trigger_cloud_sync: Callback<()>,
    delete_cloud_meal: Callback<String>,
    now_tick_ms: ReadSignal<f64>,
) -> impl IntoView {
    let today = today_ymd_local();

    let today_meals = create_memo({
        let today = today.clone();
        move |_| {
            app_state
                .get()
                .meals
                .into_iter()
                .filter(|m| m.logged_date == today)
                .collect::<Vec<_>>()
        }
    });

    let today_totals = create_memo(move |_| {
        let meals = today_meals.get();
        let cal: i32 = meals.iter().map(|m| m.calories).sum();
        let pro: f64 = meals.iter().fold(0.0, |acc, m| acc + m.protein_g).max(0.0);
        let carb: f64 = meals.iter().fold(0.0, |acc, m| acc + m.carbs_g).max(0.0);
        let fat: f64 = meals.iter().fold(0.0, |acc, m| acc + m.fat_g).max(0.0);
        let sod: i32 = meals.iter().map(|m| m.sodium_mg).sum();
        let sug: f64 = meals.iter().fold(0.0, |acc, m| acc + m.sugar_g).max(0.0);
        (cal, pro, carb, fat, sod, sug)
    });

    let today_water = create_memo({
        let today = today.clone();
        move |_| {
            app_state
                .get()
                .metrics
                .iter()
                .find(|d| d.metric_date == today)
                .map(|d| d.water_glasses)
                .unwrap_or(0)
        }
    });

    let streak_info = create_memo({
        let today = today.clone();
        move |_| {
            let st = app_state.get();
            let dates: Vec<String> = st.meals.iter().map(|m| m.logged_date.clone()).collect();
            compute_gentle_streak(&dates, &today, st.profile.streak_freeze_left as usize)
        }
    });

    let adjust_water = {
        let today = today.clone();
        move |delta: i16| {
            let t = today.clone();
            app_state.update(|st| {
                if let Some(m) = st.metrics.iter_mut().find(|d| d.metric_date == t) {
                    let next = ((m.water_glasses as i16) + delta).clamp(0, 20) as u8;
                    m.water_glasses = next;
                } else if delta > 0 {
                    st.metrics.push(DailyMetric {
                        metric_date: t,
                        water_glasses: delta as u8,
                        ..Default::default()
                    });
                }
            });
            trigger_cloud_sync.call(());
        }
    };

    let toggle_fasting = move |_| {
        app_state.update(|st| {
            if st.profile.if_started_epoch_ms.is_some() {
                st.profile.if_started_epoch_ms = None;
                toast_msg.set(Some("จบช่วงพักท้องแล้ว! เริ่มมื้อแรกด้วยโปรตีนและผักเพื่อชะลอน้ำตาลในเลือดนะครับ".to_string()));
            } else {
                st.profile.if_started_epoch_ms = Some(now_epoch_ms());
                toast_msg.set(Some(format!(
                    "เริ่มจับเวลาพักท้องสูตร {} แล้ว ดื่มน้ำเปล่า ชาไม่หวาน หรือกาแฟดำได้ตามปกติครับ",
                    st.profile.if_protocol.code()
                )));
            }
        });
        trigger_cloud_sync.call(());
    };

    let on_download_card = move |_| {
        let st = app_state.get();
        let (cal, pro, _, _, _, _) = today_totals.get();
        let streak = streak_info.get();
        let pts: Vec<(String, f64)> = st
            .metrics
            .iter()
            .filter_map(|m| m.weight_kg.map(|w| (m.metric_date.clone(), w)))
            .collect();
        let trend = compute_ewma_weight_trend(&pts);
        let delta = if trend.len() >= 2 {
            trend.last().unwrap().trend_weight_kg - trend.first().unwrap().trend_weight_kg
        } else {
            st.profile.current_weight_kg - st.profile.start_weight_kg
        };
        match download_mint_progress_card(
            &st.profile.display_name,
            streak.active_streak_days,
            delta,
            cal,
            st.profile.daily_calorie_target,
            pro,
            st.profile.protein_target_g,
            today_water.get(),
        ) {
            Ok(_) => toast_msg.set(Some("ดาวน์โหลดการ์ดสรุปผลโทนเขียวมิ้นต์ (.PNG) เรียบร้อยแล้ว!".to_string())),
            Err(e) => toast_msg.set(Some(e)),
        }
    };

    let tip_of_day = {
        let tips = daily_dietitian_tips();
        let idx = (now_epoch_ms() as usize / 86_400_000) % tips.len();
        tips[idx]
    };

    // สถานะระบบ Gemini คิดเมนูควบคุมน้ำหนัก + พิกัดสถานที่ซื้อ
    let venue_filter = create_rw_signal(String::new());
    let ai_pref_input = create_rw_signal(String::new());
    let ai_suggest_busy = create_rw_signal(false);
    let ai_custom_meals: RwSignal<Option<(String, Vec<NextMealSuggestion>)>> = create_rw_signal(None);

    let ask_gemini_for_meals = move |_| {
        let p = app_state.get_untracked().profile;
        let (cal, pro, carb, fat, sod, _) = today_totals.get_untracked();
        let req = AiMealSuggestRequest {
            remaining_kcal: (p.daily_calorie_target - cal).max(180),
            remaining_protein_g: ((p.protein_target_g as f64) - pro).max(15.0),
            remaining_carbs_g: ((p.carbs_target_g as f64) - carb).max(15.0),
            remaining_fat_g: ((p.fat_target_g as f64) - fat).max(5.0),
            current_sodium_mg: sod,
            sodium_limit_mg: p.sodium_limit_mg,
            preference_th: ai_pref_input.get_untracked(),
            venue_filter_th: venue_filter.get_untracked(),
        };

        ai_suggest_busy.set(true);
        spawn_local(async move {
            // ลำดับที่ 1: ลองให้ Chrome Built-in Gemini Nano คิดเมนู + พิกัดซื้อในเครื่องก่อน
            if let Ok(nano_res) = try_chrome_builtin_meal_suggestions(&req).await {
                ai_custom_meals.set(Some((nano_res.engine_used, nano_res.suggestions)));
                ai_suggest_busy.set(false);
                return;
            }

            // ลำดับที่ 2: เรียก Gemini Cloud API (/api/suggest-meals) บนเซิร์ฟเวอร์ Rust Axum
            let personal_key = load_personal_gemini_key();
            let mut builder = gloo_net::http::Request::post("/api/suggest-meals")
                .header("Content-Type", "application/json");
            if !personal_key.is_empty() {
                builder = builder.header("x-gemini-api-key", &personal_key);
            }

            if let Ok(ready) = builder.json(&req) {
                if let Ok(resp) = ready.send().await {
                    if let Ok(parsed) = resp.json::<AiMealSuggestResponse>().await {
                        ai_custom_meals.set(Some((parsed.engine_used, parsed.suggestions)));
                        ai_suggest_busy.set(false);
                        return;
                    }
                }
            }

            let kw = format!("{} {}", req.venue_filter_th, req.preference_th);
            let fallback = recommend_next_meals_filtered(
                req.remaining_kcal,
                req.remaining_protein_g,
                req.current_sodium_mg,
                req.sodium_limit_mg,
                &kw,
            );
            ai_custom_meals.set(Some((
                "คลังเมนูควบคุมน้ำหนักนักกำหนดอาหารไทย".to_string(),
                fallback,
            )));
            ai_suggest_busy.set(false);
        });
    };

    view! {
        // แบนเนอร์ต้อนรับกรณีผู้ใช้ใหม่ในโหมดทดลองใช้ทันที (Guest Mode)
        {move || {
            let onboarded = app_state.get().profile.onboarded;
            if !onboarded {
                view! {
                    <div class="card card-mint-tint">
                        <div class="card-header" style="margin-bottom:0.45rem;">
                            <div>
                                <h2 class="card-title">"ยินดีต้อนรับสู่ “หุ่นดี” • ทดลองใช้งานได้ทันทีไม่ต้องสมัครก่อน!"</h2>
                                <p class="card-subtitle">
                                    "คำนวณพลังงานตามหลักนักกำหนดอาหาร วิเคราะห์รูปอาหารไทยด้วย Gemini และซิงก์ขึ้นคลาวด์เมื่อคุณพร้อม"
                                </p>
                            </div>
                            <button
                                class="btn btn-primary"
                                on:click=move |_| active_tab.set("plan")
                            >
                                "ตั้งค่าข้อมูลร่างกายของคุณ (30 วินาที) →"
                            </button>
                        </div>
                    </div>
                }.into_view()
            } else {
                view! { <></> }.into_view()
            }
        }}

        // แถบสถิติวันต่อเนื่อง (Gentle Streak + วันพักฟรี + ปุ่มแชร์การ์ด PNG)
        <div class="card">
            <div class="card-header" style="margin-bottom:0.55rem;">
                <div>
                    <div style="display:flex; align-items:center; gap:0.5rem; flex-wrap:wrap;">
                        <span class="pill pill-mint tabular">
                            {move || format!("🔥 ต่อเนื่อง {} วัน", streak_info.get().active_streak_days)}
                        </span>
                        <span class="pill pill-sky tabular">
                            {move || format!("🛡️ วันพักฟรีคงเหลือ {} วัน", streak_info.get().freezes_remaining)}
                        </span>
                    </div>
                    <p class="card-subtitle" style="margin-top:0.4rem;">
                        {move || streak_info.get().encouragement_th}
                    </p>
                </div>
                <button class="btn btn-soft btn-sm" on:click=on_download_card>
                    "📥 บันทึกการ์ดสรุปผล (.PNG)"
                </button>
            </div>
            <div class="tip-banner">
                {tip_of_day}
            </div>
        </div>

        // การ์ดหลัก: วงแหวนพลังงานสีเขียวมิ้นต์ + สารอาหารหลัก + น้ำดื่ม
        <div class="card">
            <div class="card-header">
                <div>
                    <h2 class="card-title">"สรุปพลังงานและสารอาหารวันนี้"</h2>
                    <p class="card-subtitle tabular">
                        {move || {
                            let p = app_state.get().profile;
                            format!(
                                "เป้าหมายปลอดภัย {} แคลอรี่/วัน • งบรายสัปดาห์ {} แคลอรี่",
                                p.daily_calorie_target,
                                p.daily_calorie_target * 7
                            )
                        }}
                    </p>
                </div>
                <div style="display:flex; gap:0.45rem; flex-wrap:wrap;">
                    <button class="btn btn-primary btn-sm" on:click=move |_| active_tab.set("ai")>
                        "📸 ถ่ายรูป / พูดบันทึกด้วย Gemini"
                    </button>
                    <button class="btn btn-outline btn-sm" on:click=move |_| active_tab.set("catalog")>
                        "+ เลือกเมนูไทยด่วน"
                    </button>
                </div>
            </div>

            <div class="hero-summary">
                // SVG Calorie Ring
                <div class="ring-box">
                    {move || {
                        let target_cal = app_state.get().profile.daily_calorie_target.max(1000);
                        let (eaten, _, _, _, _, _) = today_totals.get();
                        let remain = target_cal - eaten;
                        let ratio = ((eaten as f64) / (target_cal as f64)).clamp(0.0, 1.0);
                        let circum = 389.55; // 2 * pi * 62
                        let offset = circum * (1.0 - ratio);
                        let stroke_color = if remain >= 0 { "#14b8a6" } else { "#f97316" };
                        let label_top = if remain >= 0 { "ทานได้อีก" } else { "เกินงบวันนี้" };
                        let num_txt = if remain >= 0 {
                            format!("{}", remain)
                        } else {
                            format!("+{}", remain.abs())
                        };

                        view! {
                            <div class="ring-wrap">
                                <svg width="156" height="156" viewBox="0 0 156 156" style="transform:rotate(-90deg);">
                                    <circle cx="78" cy="78" r="62" fill="none" stroke="#e6f7f4" stroke-width="13" />
                                    <circle
                                        cx="78"
                                        cy="78"
                                        r="62"
                                        fill="none"
                                        stroke=stroke_color
                                        stroke-width="13"
                                        stroke-linecap="round"
                                        stroke-dasharray=format!("{:.2}", circum)
                                        stroke-dashoffset=format!("{:.2}", offset)
                                    />
                                </svg>
                                <div class="ring-center">
                                    <span style="font-size:0.76rem; color:var(--ink-500); font-weight:600;">{label_top}</span>
                                    <span class="ring-big tabular">{num_txt}</span>
                                    <span style="font-size:0.75rem; color:var(--ink-500);">"แคลอรี่"</span>
                                </div>
                            </div>
                            <div class="tabular" style="font-size:0.82rem; color:var(--ink-500); margin-top:0.35rem; font-weight:600;">
                                {format!("ทานแล้ว {} / {} แคลอรี่", eaten, target_cal)}
                            </div>
                        }
                    }}
                </div>

                // Macro Progress Bars
                <div class="macro-list">
                    {move || {
                        let p = app_state.get().profile;
                        let (_, pro, carb, fat, _, _) = today_totals.get();
                        let pro_pct = ((pro / (p.protein_target_g.max(1) as f64)) * 100.0).clamp(0.0, 100.0);
                        let carb_pct = ((carb / (p.carbs_target_g.max(1) as f64)) * 100.0).clamp(0.0, 100.0);
                        let fat_pct = ((fat / (p.fat_target_g.max(1) as f64)) * 100.0).clamp(0.0, 100.0);

                        view! {
                            <div>
                                <div style="display:flex; justify-content:space-between; font-size:0.84rem; font-weight:600; margin-bottom:0.25rem;">
                                    <span>"💪 โปรตีน (รักษามวลกล้ามเนื้อ)"</span>
                                    <span class="tabular" style="color:var(--protein-sky);">{format!("{:.0} / {} กรัม", pro, p.protein_target_g)}</span>
                                </div>
                                <div class="bar-track">
                                    <div class="bar-fill" style=format!("width:{:.1}%; background:var(--protein-sky);", pro_pct)></div>
                                </div>
                            </div>

                            <div>
                                <div style="display:flex; justify-content:space-between; font-size:0.84rem; font-weight:600; margin-bottom:0.25rem;">
                                    <span>"🍚 คาร์โบไฮเดรต (ข้าว-แป้ง)"</span>
                                    <span class="tabular" style="color:var(--carb-amber);">{format!("{:.0} / {} กรัม", carb, p.carbs_target_g)}</span>
                                </div>
                                <div class="bar-track">
                                    <div class="bar-fill" style=format!("width:{:.1}%; background:var(--carb-amber);", carb_pct)></div>
                                </div>
                            </div>

                            <div>
                                <div style="display:flex; justify-content:space-between; font-size:0.84rem; font-weight:600; margin-bottom:0.25rem;">
                                    <span>"🥑 ไขมันดี"</span>
                                    <span class="tabular" style="color:var(--fat-coral);">{format!("{:.0} / {} กรัม", fat, p.fat_target_g)}</span>
                                </div>
                                <div class="bar-track">
                                    <div class="bar-fill" style=format!("width:{:.1}%; background:var(--fat-coral);", fat_pct)></div>
                                </div>
                            </div>
                        }
                    }}

                    // สัดส่วนจานสุขภาพ 2:1:1 & น้ำดื่ม
                    <div style="display:flex; align-items:center; justify-content:space-between; gap:0.65rem; flex-wrap:wrap; padding-top:0.4rem; border-top:1px solid var(--border-neutral);">
                        <div style="display:flex; align-items:center; gap:0.5rem;">
                            <span style="font-size:0.85rem; font-weight:600;">"💧 น้ำดื่มวันนี้:"</span>
                            <span class="pill pill-mint tabular">
                                {move || format!("{} / {} แก้ว", today_water.get(), app_state.get().profile.water_target_glasses)}
                            </span>
                        </div>
                        <div style="display:flex; gap:0.35rem;">
                            <button class="btn btn-outline btn-sm" on:click={let f = adjust_water.clone(); move |_| f(-1)}>"- 1"</button>
                            <button class="btn btn-soft btn-sm" on:click={let f = adjust_water.clone(); move |_| f(1)}>"+ ดื่มน้ำ 1 แก้ว"</button>
                        </div>
                    </div>
                </div>
            </div>
        </div>

        // แถว 2 คอลัมน์: เรดาร์โซเดียม/น้ำตาลแฝง (ฟีเจอร์ 5) + ตัวจับเวลาพักท้อง IF
        <div class="grid-2">
            // ฟีเจอร์ 5: เรดาร์เตือนโซเดียม & น้ำตาลแฝง
            <div class="card">
                <div class="card-header" style="margin-bottom:0.6rem;">
                    <div>
                        <h3 class="card-title">"🧂 เรดาร์โซเดียม & น้ำตาลแฝง"</h3>
                        <p class="card-subtitle">"ป้องกันอาการตัวบวมน้ำจากส้มตำ ยำ น้ำซุป และชานม"</p>
                    </div>
                </div>
                {move || {
                    let p = app_state.get().profile;
                    let (_, _, _, _, sod, sug) = today_totals.get();
                    let sod_pct = ((sod as f64) / (p.sodium_limit_mg.max(1) as f64) * 100.0).clamp(0.0, 100.0);
                    let sug_pct = ((sug / (p.sugar_limit_g.max(1) as f64)) * 100.0).clamp(0.0, 100.0);
                    let sod_high = sod > p.sodium_limit_mg;

                    view! {
                        <div style="display:flex; flex-direction:column; gap:0.7rem;">
                            <div>
                                <div style="display:flex; justify-content:space-between; font-size:0.82rem; font-weight:600; margin-bottom:0.2rem;">
                                    <span>"โซเดียมรวมวันนี้"</span>
                                    <span class="tabular">{format!("{} / {} มก.", sod, p.sodium_limit_mg)}</span>
                                </div>
                                <div class="bar-track">
                                    <div
                                        class="bar-fill"
                                        style=format!(
                                            "width:{:.1}%; background:{};",
                                            sod_pct,
                                            if sod_high { "#ea580c" } else { "#0d9488" }
                                        )
                                    ></div>
                                </div>
                            </div>

                            <div>
                                <div style="display:flex; justify-content:space-between; gap:0.5rem; font-size:0.82rem; font-weight:600; margin-bottom:0.2rem;">
                                    <span>"น้ำตาลรวมวันนี้ (เกณฑ์ปลอดภัย)"</span>
                                    <span class="tabular" style="white-space:nowrap;">{format!("{:.1} / {} กรัม", sug, p.sugar_limit_g)}</span>
                                </div>
                                <div class="bar-track">
                                    <div
                                        class="bar-fill"
                                        style=format!(
                                            "width:{:.1}%; background:{};",
                                            sug_pct,
                                            if sug > (p.sugar_limit_g as f64) { "#ea580c" } else { "#14b8a6" }
                                        )
                                    ></div>
                                </div>
                            </div>

                            {if sod_high {
                                view! {
                                    <div class="warn-banner">
                                        "หมายเหตุนักกำหนดอาหาร: วันนี้โซเดียมเกิน 2,000 มก. พรุ่งนี้เช้าน้ำหนักบนตาชั่งอาจขึ้นชั่วคราว 0.4–0.8 กก. จากการอุ้มน้ำ ไม่ใช่ไขมันเพิ่มขึ้นนะครับ แนะนำดื่มน้ำเปล่าเพิ่ม 2 แก้ว"
                                    </div>
                                }.into_view()
                            } else {
                                view! {
                                    <div style="font-size:0.8rem; color:var(--ink-500);">
                                        "โซเดียมและน้ำตาลวันนี้ยังอยู่ในเกณฑ์สมดุลดี ไม่เสี่ยงบวมน้ำครับ"
                                    </div>
                                }.into_view()
                            }}
                        </div>
                    }
                }}
            </div>

            // ตัวจับเวลาพักท้อง (IF Timer)
            <div class="card">
                <div class="card-header" style="margin-bottom:0.6rem;">
                    <div>
                        <h3 class="card-title">"⏱️ ช่วงเวลาพักท้อง (IF)"</h3>
                        <p class="card-subtitle">"ช่วยให้ระดับอินซูลินลดลงและดึงไขมันสะสมมาใช้ได้ดีขึ้น"</p>
                    </div>
                    <select
                        class="select"
                        style="width:auto; padding:0.32rem 0.6rem; font-size:0.8rem;"
                        on:change=move |ev| {
                            let val = event_target_value(&ev);
                            app_state.update(|st| st.profile.if_protocol = IfProtocol::from_code(&val));
                            trigger_cloud_sync.call(());
                        }
                    >
                        {[IfProtocol::If16_8, IfProtocol::If14_10, IfProtocol::If18_6, IfProtocol::If12_12]
                            .into_iter()
                            .map(|proto| {
                                view! {
                                    <option
                                        value=proto.code()
                                        selected=move || app_state.get().profile.if_protocol == proto
                                    >
                                        {format!("สูตร {}", proto.code())}
                                    </option>
                                }
                            })
                            .collect_view()}
                    </select>
                </div>

                {move || {
                    let st = app_state.get();
                    let goal_hrs = st.profile.if_protocol.fast_hours();
                    let now_ms = now_tick_ms.get();

                    if let Some(start_ms) = st.profile.if_started_epoch_ms {
                        let elapsed_sec = ((now_ms - start_ms).max(0.0) / 1000.0) as u64;
                        let hrs = elapsed_sec / 3600;
                        let mins = (elapsed_sec % 3600) / 60;
                        let secs = elapsed_sec % 60;
                        let pct = (((elapsed_sec as f64) / (goal_hrs * 3600.0)) * 100.0).clamp(0.0, 100.0);
                        let reached = (elapsed_sec as f64) >= (goal_hrs * 3600.0);

                        view! {
                            <div style="display:flex; flex-direction:column; gap:0.65rem;">
                                <div style="display:flex; justify-content:space-between; align-items:baseline;">
                                    <span class="tabular" style="font-size:1.5rem; font-weight:700; color:var(--mint-700);">
                                        {format!("{:02}:{:02}:{:02} ชม.", hrs, mins, secs)}
                                    </span>
                                    <span class="pill pill-mint tabular">
                                        {if reached {
                                            "ครบเป้าหมายพักท้องแล้ว!".to_string()
                                        } else {
                                            format!("เป้าหมาย {:.0} ชม. ({:.0}%)", goal_hrs, pct)
                                        }}
                                    </span>
                                </div>
                                <div class="bar-track">
                                    <div class="bar-fill" style=format!("width:{:.1}%; background:var(--mint-600);", pct)></div>
                                </div>
                                <button class="btn btn-outline btn-sm" on:click=toggle_fasting>
                                    "จบช่วงพักท้อง & เริ่มมื้ออาหาร"
                                </button>
                            </div>
                        }.into_view()
                    } else {
                        view! {
                            <div style="display:flex; flex-direction:column; gap:0.65rem;">
                                <p style="margin:0; font-size:0.84rem; color:var(--ink-700);">
                                    {format!(
                                        "ปัจจุบันเลือก {} — กดเริ่มจับเวลาหลังทานมื้อเย็นเสร็จได้เลยครับ",
                                        st.profile.if_protocol.label_th()
                                    )}
                                </p>
                                <button class="btn btn-primary btn-sm" on:click=toggle_fasting>
                                    "▶ เริ่มจับเวลาพักท้องตอนนี้"
                                </button>
                            </div>
                        }.into_view()
                    }
                }}
            </div>
        </div>

        // ฟีเจอร์ 3 + Gemini Meal & Store Ideator: แนะนำและคิดเมนูควบคุมน้ำหนักพร้อมสถานที่ขายจริง
        <div class="card card-mint-tint">
            <div class="card-header" style="margin-bottom:0.6rem;">
                <div>
                    <h3 class="card-title">"🍽️ มื้อถัดไปกินอะไรดี? & ให้ Gemini คิดเมนูคุมน้ำหนักพร้อมสถานที่ขาย"</h3>
                    <p class="card-subtitle">
                        {move || {
                            let p = app_state.get().profile;
                            let (cal, pro, carb, _, _, _) = today_totals.get();
                            let rem_cal = (p.daily_calorie_target - cal).max(0);
                            let rem_pro = ((p.protein_target_g as f64) - pro).max(0.0);
                            let rem_carb = ((p.carbs_target_g as f64) - carb).max(0.0);
                            format!(
                                "โควตาคงเหลือ {} แคลอรี่ • โปรตีนอีก {:.0}g • คาร์โบไฮเดรตอีก {:.0}g",
                                rem_cal, rem_pro, rem_carb
                            )
                        }}
                    </p>
                </div>
                {move || {
                    ai_custom_meals.get().map(|(eng, _)| {
                        view! { <span class="pill pill-mint">{format!("✨ {}", eng)}</span> }
                    })
                }}
            </div>

            // ตัวเลือกพิกัดร้านค้าใกล้ตัว
            <div style="margin-bottom:0.65rem;">
                <span class="field-label">"เลือกสถานที่ซื้อที่คุณสะดวกตอนนี้:"</span>
                <div class="chip-row">
                    {[
                        ("", "ทุกสถานที่"),
                        ("7-Eleven", "🏪 7-Eleven / ร้านสะดวกซื้อ"),
                        ("ตามสั่ง", "🍳 ร้านอาหารตามสั่ง"),
                        ("ศูนย์อาหาร", "🏬 ฟู้ดคอร์ท / ห้าง / ซูเปอร์มาร์เก็ต"),
                        ("ตลาด", "🌶️ ตลาดนัด / ร้านส้มตำ-ปลาเผา"),
                        ("ก๋วยเตี๋ยว", "🍜 ร้านก๋วยเตี๋ยว / เกาเหลา"),
                    ]
                    .into_iter()
                    .map(|(val, lbl)| {
                        view! {
                            <button
                                class=move || if venue_filter.get() == val { "chip selected" } else { "chip" }
                                on:click=move |_| {
                                    venue_filter.set(val.to_string());
                                    ai_custom_meals.set(None);
                                }
                            >
                                {lbl}
                            </button>
                        }
                    })
                    .collect_view()}
                </div>
            </div>

            // ช่องสั่งให้ Gemini คิดเมนูใหม่พร้อมสถานที่ขายตามความอยากกิน
            <div style="display:flex; gap:0.5rem; flex-wrap:wrap; margin-bottom:0.85rem;">
                <input
                    type="text"
                    class="input"
                    style="flex:1; min-width:220px;"
                    placeholder="บอก Gemini เช่น อยากกินของแซ่บไม่อ้วน, เมนูเส้นอุ่นๆ แถวออฟฟิศ, ของกินใน Lotus's / Tops..."
                    prop:value=move || ai_pref_input.get()
                    on:input=move |ev| ai_pref_input.set(event_target_value(&ev))
                />
                <button
                    class="btn btn-primary"
                    disabled=move || ai_suggest_busy.get()
                    on:click=ask_gemini_for_meals
                >
                    {move || if ai_suggest_busy.get() {
                        "⏳ Gemini กำลังคิดเมนู & พิกัดซื้อ..."
                    } else {
                        "✨ ให้ Gemini คิดเมนู + สถานที่ขาย"
                    }}
                </button>
            </div>

            <div style="display:flex; flex-direction:column; gap:0.6rem;">
                {move || {
                    let suggestions = if let Some((_, custom_list)) = ai_custom_meals.get() {
                        custom_list
                    } else {
                        let p = app_state.get().profile;
                        let (cal, pro, _, _, sod, _) = today_totals.get();
                        recommend_next_meals_filtered(
                            p.daily_calorie_target - cal,
                            (p.protein_target_g as f64) - pro,
                            sod,
                            p.sodium_limit_mg,
                            &venue_filter.get(),
                        )
                    };

                    suggestions
                        .into_iter()
                        .map(|sug| {
                            let sug_for_add = sug.clone();
                            let sug_for_fav = sug.clone();
                            view! {
                                <div class="meal-row" style="background:#ffffff;">
                                    <div style="min-width:0;">
                                        <div style="font-weight:700; font-size:0.93rem; color:var(--ink-900);">
                                            {sug.title}
                                        </div>
                                        <div style="font-size:0.8rem; font-weight:700; color:var(--mint-700); margin-top:0.15rem;">
                                            {format!("📍 ซื้อได้ที่: {}", sug.where_to_find_th)}
                                        </div>
                                        <div class="tabular" style="font-size:0.8rem; color:var(--ink-700); font-weight:600; margin-top:0.15rem;">
                                            {format!(
                                                "{} แคลอรี่ • โปรตีน {:.1}g • คาร์บ {:.1}g • ไขมัน {:.1}g • โซเดียม {} มก.",
                                                sug.calories, sug.protein_g, sug.carbs_g, sug.fat_g, sug.sodium_mg
                                            )}
                                        </div>
                                        <div style="font-size:0.78rem; color:var(--ink-500); margin-top:0.15rem;">
                                            {sug.reason_th}
                                        </div>
                                    </div>
                                    <div style="display:flex; flex-direction:column; gap:0.35rem; flex-shrink:0;">
                                        <button
                                            class="btn btn-soft btn-sm"
                                            on:click=move |_| {
                                                let entry = MealEntry {
                                                    client_entry_id: generate_client_id("rec"),
                                                    logged_date: today_ymd_local(),
                                                    meal_slot: MealSlot::Dinner,
                                                    title: sug_for_add.title.clone(),
                                                    portion_label: format!("{} • 📍 {}", sug_for_add.portion_label, sug_for_add.where_to_find_th),
                                                    calories: sug_for_add.calories,
                                                    protein_g: sug_for_add.protein_g,
                                                    carbs_g: sug_for_add.carbs_g,
                                                    fat_g: sug_for_add.fat_g,
                                                    sodium_mg: sug_for_add.sodium_mg,
                                                    sugar_g: sug_for_add.sugar_g,
                                                    source_kind: "recommender".to_string(),
                                                    items_breakdown: Vec::new(),
                                                    created_epoch_ms: now_epoch_ms(),
                                                };
                                                app_state.update(|st| st.meals.insert(0, entry));
                                                toast_msg.set(Some("บันทึกเมนูแนะนำเข้าสมุดวันนี้เรียบร้อยแล้ว!".to_string()));
                                                trigger_cloud_sync.call(());
                                            }
                                        >
                                            "+ บันทึกมื้อนี้"
                                        </button>
                                        <button
                                            class="btn btn-outline btn-sm"
                                            on:click=move |_| {
                                                let fav = FavoriteMeal {
                                                    client_fav_id: generate_client_id("fav"),
                                                    title: sug_for_fav.title.clone(),
                                                    portion_label: format!("📍 {}", sug_for_fav.where_to_find_th),
                                                    calories: sug_for_fav.calories,
                                                    protein_g: sug_for_fav.protein_g,
                                                    carbs_g: sug_for_fav.carbs_g,
                                                    fat_g: sug_for_fav.fat_g,
                                                    sodium_mg: sug_for_fav.sodium_mg,
                                                    sugar_g: sug_for_fav.sugar_g,
                                                };
                                                app_state.update(|st| {
                                                    if !st.favorites.iter().any(|x| x.title == fav.title) {
                                                        st.favorites.insert(0, fav);
                                                    }
                                                });
                                                toast_msg.set(Some("⭐ เก็บเมนูนี้เข้าชุดมื้อประจำ 1 แตะแล้ว!".to_string()));
                                                trigger_cloud_sync.call(());
                                            }
                                        >
                                            "⭐ เก็บไว้กินประจำ"
                                        </button>
                                    </div>
                                </div>
                            }
                        })
                        .collect_view()
                }}
            </div>
        </div>

        // สมุดรายการอาหารที่ทานวันนี้ (พร้อมรูปย่อในเครื่องตามข้อ 3.2 + ปุ่มเก็บเป็นมื้อประจำ)
        <div class="card">
            <div class="card-header">
                <div>
                    <h3 class="card-title">"📒 รายการอาหารที่บันทึกวันนี้"</h3>
                    <p class="card-subtitle">"รูปถ่ายอาหารจะแสดงจากหน่วยความจำในเครื่องของคุณโดยไม่เปลืองพื้นที่คลาวด์"</p>
                </div>
            </div>

            {move || {
                let meals = today_meals.get();
                let thumbs = load_local_thumbnails();

                if meals.is_empty() {
                    view! {
                        <div style="text-align:center; padding:1.4rem 0.5rem; color:var(--ink-500); font-size:0.9rem;">
                            "วันนี้ยังไม่มีรายการอาหารที่บันทึก ลองกดปุ่ม “ถ่ายรูป / พูดบันทึกด้วย Gemini” หรือเลือกจากคลังอาหารไทยได้เลยครับ"
                        </div>
                    }.into_view()
                } else {
                    view! {
                        <div style="display:flex; flex-direction:column; gap:0.6rem;">
                            {meals
                                .into_iter()
                                .map(|m| {
                                    let thumb_opt = thumbs.get(&m.client_entry_id).cloned();
                                    let cid_del = m.client_entry_id.clone();
                                    let fav_copy = m.clone();

                                    view! {
                                        <div class="meal-row">
                                            <div style="display:flex; align-items:center; gap:0.75rem; min-width:0;">
                                                {if let Some(src) = thumb_opt {
                                                    view! { <img src=src alt="รูปอาหาร" class="meal-thumb" /> }.into_view()
                                                } else {
                                                    view! { <></> }.into_view()
                                                }}
                                                <div style="min-width:0;">
                                                    <div style="font-size:0.75rem; font-weight:700; color:var(--mint-700);">
                                                        {m.meal_slot.label_th()}
                                                        {if !m.portion_label.is_empty() {
                                                            format!(" • {}", m.portion_label)
                                                        } else {
                                                            String::new()
                                                        }}
                                                    </div>
                                                    <div style="font-weight:700; font-size:0.93rem;">{m.title}</div>
                                                    <div class="tabular" style="font-size:0.8rem; color:var(--ink-500);">
                                                        {format!(
                                                            "{} แคล • โปรตีน {:.0}g • คาร์บ {:.0}g • ไขมัน {:.0}g • โซเดียม {} มก.",
                                                            m.calories, m.protein_g, m.carbs_g, m.fat_g, m.sodium_mg
                                                        )}
                                                    </div>
                                                </div>
                                            </div>

                                            <div style="display:flex; align-items:center; gap:0.35rem; flex-shrink:0;">
                                                <button
                                                    class="btn btn-outline btn-sm"
                                                    title="เก็บเป็นมื้อประจำกดซ้ำ 1 แตะ"
                                                    on:click=move |_| {
                                                        let fav = FavoriteMeal {
                                                            client_fav_id: generate_client_id("fav"),
                                                            title: fav_copy.title.clone(),
                                                            portion_label: fav_copy.portion_label.clone(),
                                                            calories: fav_copy.calories,
                                                            protein_g: fav_copy.protein_g,
                                                            carbs_g: fav_copy.carbs_g,
                                                            fat_g: fav_copy.fat_g,
                                                            sodium_mg: fav_copy.sodium_mg,
                                                            sugar_g: fav_copy.sugar_g,
                                                        };
                                                        app_state.update(|st| {
                                                            if !st.favorites.iter().any(|x| x.title == fav.title && x.calories == fav.calories) {
                                                                st.favorites.insert(0, fav);
                                                            }
                                                        });
                                                        toast_msg.set(Some("⭐ บันทึกเข้า 'ชุดมื้อประจำ 1 แตะ' เรียบร้อยแล้ว!".to_string()));
                                                        trigger_cloud_sync.call(());
                                                    }
                                                >
                                                    "⭐ มื้อประจำ"
                                                </button>
                                                <button
                                                    class="btn btn-outline btn-sm"
                                                    on:click=move |_| {
                                                        let id_to_rm = cid_del.clone();
                                                        app_state.update(|st| st.meals.retain(|x| x.client_entry_id != id_to_rm));
                                                        delete_cloud_meal.call(cid_del.clone());
                                                        toast_msg.set(Some("ลบรายการอาหารแล้ว".to_string()));
                                                    }
                                                >
                                                    "ลบ"
                                                </button>
                                            </div>
                                        </div>
                                    }
                                })
                                .collect_view()}
                        </div>
                    }.into_view()
                }
            }}
        </div>
    }
}
