use crate::browser_apis::{
    load_personal_gemini_key, save_auth_session, save_personal_gemini_key, AuthSession,
};
use crate::supabase_client::{supabase_sign_in, supabase_sign_up};
use hoondee_shared::{
    apply_plan_to_profile, calculate_clinical_plan, ActivityLevel, AppStateData, Gender, PaceGoal,
};
use leptos::*;

#[component]
pub fn PlanAndAccountTab(
    app_state: RwSignal<AppStateData>,
    auth_session: RwSignal<Option<AuthSession>>,
    supabase_cfg: ReadSignal<(String, String)>,
    active_tab: RwSignal<&'static str>,
    toast_msg: RwSignal<Option<String>>,
    trigger_cloud_sync: Callback<()>,
    is_syncing: ReadSignal<bool>,
) -> impl IntoView {
    let init = app_state.get_untracked().profile;

    let name_in = create_rw_signal(init.display_name);
    let gender_in = create_rw_signal(init.gender);
    let age_in = create_rw_signal(init.age_years.to_string());
    let height_in = create_rw_signal(format!("{:.0}", init.height_cm));
    let weight_in = create_rw_signal(format!("{:.1}", init.current_weight_kg));
    let target_w_in = create_rw_signal(format!("{:.1}", init.target_weight_kg));
    let waist_in = create_rw_signal(
        init.waist_cm
            .map(|w| format!("{:.0}", w))
            .unwrap_or_else(|| "80".to_string()),
    );
    let activity_in = create_rw_signal(init.activity_level);
    let pace_in = create_rw_signal(init.pace_goal);

    // บัญชี Supabase Auth
    let email_in = create_rw_signal(String::new());
    let pass_in = create_rw_signal(String::new());
    let auth_busy = create_rw_signal(false);

    // คีย์ Gemini ส่วนตัว (ตัวเลือกเสริมสำหรับมือถือ)
    let gemini_key_in = create_rw_signal(load_personal_gemini_key());

    let preview_plan = create_memo(move |_| {
        let age = age_in.get().parse::<u8>().unwrap_or(30).clamp(13, 100);
        let h = height_in.get().parse::<f64>().unwrap_or(162.0).clamp(120.0, 230.0);
        let cw = weight_in.get().parse::<f64>().unwrap_or(65.0).clamp(30.0, 260.0);
        let tw = target_w_in.get().parse::<f64>().unwrap_or(56.0).clamp(30.0, 260.0);
        let ws = waist_in.get().parse::<f64>().ok();
        calculate_clinical_plan(
            gender_in.get(),
            age,
            h,
            cw,
            tw,
            ws,
            activity_in.get(),
            pace_in.get(),
        )
    });

    let save_clinical_profile = move |_| {
        let age = age_in.get().parse::<u8>().unwrap_or(30).clamp(13, 100);
        let h = height_in.get().parse::<f64>().unwrap_or(162.0).clamp(120.0, 230.0);
        let cw = weight_in.get().parse::<f64>().unwrap_or(65.0).clamp(30.0, 260.0);
        let tw = target_w_in.get().parse::<f64>().unwrap_or(56.0).clamp(30.0, 260.0);
        let ws = waist_in.get().parse::<f64>().ok();

        app_state.update(|st| {
            if !st.profile.onboarded {
                st.profile.start_weight_kg = cw;
            }
            st.profile.display_name = if name_in.get().trim().is_empty() {
                "ผู้ใช้งานหุ่นดี".to_string()
            } else {
                name_in.get().trim().to_string()
            };
            st.profile.gender = gender_in.get();
            st.profile.age_years = age;
            st.profile.height_cm = h;
            st.profile.current_weight_kg = cw;
            st.profile.target_weight_kg = tw;
            st.profile.waist_cm = ws;
            st.profile.activity_level = activity_in.get();
            st.profile.pace_goal = pace_in.get();
            st.profile.onboarded = true;
            apply_plan_to_profile(&mut st.profile);
        });

        toast_msg.set(Some("บันทึกแผนโภชนาการส่วนบุคคลเรียบร้อยแล้ว!".to_string()));
        trigger_cloud_sync.call(());
        active_tab.set("dashboard");
    };

    let do_auth = move |is_signup: bool| {
        let email = email_in.get().trim().to_string();
        let pass = pass_in.get();
        if !email.contains('@') || pass.len() < 6 {
            toast_msg.set(Some("กรุณากรอกอีเมลให้ถูกต้อง และตั้งรหัสผ่านอย่างน้อย 6 ตัวอักษรครับ".to_string()));
            return;
        }
        let (url, anon) = supabase_cfg.get_untracked();
        auth_busy.set(true);
        spawn_local(async move {
            let res = if is_signup {
                supabase_sign_up(&url, &anon, &email, &pass).await
            } else {
                supabase_sign_in(&url, &anon, &email, &pass).await
            };
            auth_busy.set(false);
            match res {
                Ok(sess) => {
                    save_auth_session(Some(&sess));
                    auth_session.set(Some(sess));
                    pass_in.set(String::new());
                    toast_msg.set(Some("เชื่อมต่อบัญชีสำเร็จ! กำลังซิงก์ข้อมูลจากโหมดทดลองใช้ขึ้น Supabase Cloud...".to_string()));
                    trigger_cloud_sync.call(());
                }
                Err(e) => toast_msg.set(Some(e)),
            }
        });
    };

    view! {
        // ส่วนที่ 1: บัญชีสมาชิก & ซิงก์ข้อมูลข้ามเครื่องผ่าน Supabase Cloud
        <div class="card card-mint-tint">
            <div class="card-header">
                <div>
                    <h2 class="card-title">"☁️ ซิงก์ข้อมูลข้ามเครื่องผ่านคลาวด์ (Supabase)"</h2>
                    <p class="card-subtitle">
                        "ใช้งานโหมดทดลองใช้ได้ทันที และเมื่อสมัครสมาชิกหรือเข้าสู่ระบบ ข้อมูลในเครื่องทั้งหมดจะซิงก์ขึ้นคลาวด์อัตโนมัติ"
                    </p>
                </div>
            </div>

            {move || {
                if let Some(sess) = auth_session.get() {
                    view! {
                        <div style="display:flex; align-items:center; justify-content:space-between; gap:0.75rem; flex-wrap:wrap;">
                            <div>
                                <div style="font-weight:700; color:var(--mint-700);">
                                    {format!("✅ เข้าสู่ระบบแล้วในบัญชี: {}", sess.email)}
                                </div>
                                <div style="font-size:0.81rem; color:var(--ink-500);">
                                    "ข้อมูลโปรไฟล์ มื้ออาหาร น้ำดื่ม และน้ำหนัก ถูกปกป้องด้วย Row-Level Security ส่วนตัวของคุณคนเดียว"
                                </div>
                            </div>
                            <div style="display:flex; gap:0.5rem; flex-wrap:wrap;">
                                <button
                                    class="btn btn-primary btn-sm"
                                    disabled=move || is_syncing.get()
                                    on:click=move |_| trigger_cloud_sync.call(())
                                >
                                    {move || if is_syncing.get() { "กำลังซิงก์..." } else { "🔄 ซิงก์ข้อมูลตอนนี้" }}
                                </button>
                                <button
                                    class="btn btn-outline btn-sm"
                                    on:click=move |_| {
                                        save_auth_session(None);
                                        auth_session.set(None);
                                        toast_msg.set(Some("ออกจากระบบแล้ว (ข้อมูลในเครื่องยังคงใช้งานต่อในโหมดทดลองใช้ได้ตามปกติ)".to_string()));
                                    }
                                >
                                    "ออกจากระบบ"
                                </button>
                            </div>
                        </div>
                    }.into_view()
                } else {
                    view! {
                        <div style="display:grid; grid-template-columns:repeat(auto-fit, minmax(200px, 1fr)); gap:0.65rem; align-items:end;">
                            <div>
                                <label class="field-label">"อีเมลของคุณ"</label>
                                <input
                                    type="email"
                                    class="input"
                                    placeholder="name@example.com"
                                    prop:value=move || email_in.get()
                                    on:input=move |ev| email_in.set(event_target_value(&ev))
                                />
                            </div>
                            <div>
                                <label class="field-label">"รหัสผ่าน (อย่างน้อย 6 ตัวอักษร)"</label>
                                <input
                                    type="password"
                                    class="input"
                                    placeholder="••••••"
                                    prop:value=move || pass_in.get()
                                    on:input=move |ev| pass_in.set(event_target_value(&ev))
                                />
                            </div>
                            <div style="display:flex; gap:0.5rem; flex-wrap:wrap;">
                                <button
                                    class="btn btn-primary"
                                    disabled=move || auth_busy.get()
                                    on:click=move |_| do_auth(true)
                                >
                                    "สมัครสมาชิก & ซิงก์ทันที"
                                </button>
                                <button
                                    class="btn btn-outline"
                                    disabled=move || auth_busy.get()
                                    on:click=move |_| do_auth(false)
                                >
                                    "เข้าสู่ระบบ"
                                </button>
                            </div>
                        </div>
                    }.into_view()
                }
            }}
        </div>

        // ส่วนที่ 2: เครื่องคำนวณโภชนาการคลินิก (Mifflin-St Jeor + เกณฑ์เอเชีย กรมอนามัย)
        <div class="card">
            <div class="card-header">
                <div>
                    <h2 class="card-title">"🩺 ประเมินร่างกาย & ตั้งเป้าหมายตามหลักนักกำหนดอาหาร"</h2>
                    <p class="card-subtitle">"ใช้สมการ Mifflin-St Jeor และเกณฑ์ดัชนีมวลกายคนเอเชียของกรมอนามัย พร้อมระบบป้องกันระบบเผาผลาญพัง"</p>
                </div>
            </div>

            <div style="display:grid; grid-template-columns:repeat(auto-fit, minmax(180px, 1fr)); gap:0.75rem;">
                <div>
                    <label class="field-label">"ชื่อเล่นของคุณ"</label>
                    <input
                        type="text"
                        class="input"
                        prop:value=move || name_in.get()
                        on:input=move |ev| name_in.set(event_target_value(&ev))
                    />
                </div>

                <div>
                    <label class="field-label">"เพศกำเนิด (ใช้ในสมการเผาผลาญ)"</label>
                    <div class="chip-row">
                        <button
                            class=move || if gender_in.get() == Gender::Female { "chip selected" } else { "chip" }
                            on:click=move |_| gender_in.set(Gender::Female)
                        >
                            "หญิง"
                        </button>
                        <button
                            class=move || if gender_in.get() == Gender::Male { "chip selected" } else { "chip" }
                            on:click=move |_| gender_in.set(Gender::Male)
                        >
                            "ชาย"
                        </button>
                    </div>
                </div>

                <div>
                    <label class="field-label">"อายุ (ปี)"</label>
                    <input
                        type="number"
                        class="input tabular"
                        prop:value=move || age_in.get()
                        on:input=move |ev| age_in.set(event_target_value(&ev))
                    />
                </div>

                <div>
                    <label class="field-label">"ส่วนสูง (ซม.)"</label>
                    <input
                        type="number"
                        class="input tabular"
                        prop:value=move || height_in.get()
                        on:input=move |ev| height_in.set(event_target_value(&ev))
                    />
                </div>

                <div>
                    <label class="field-label">"น้ำหนักปัจจุบัน (กก.)"</label>
                    <input
                        type="number"
                        step="0.1"
                        class="input tabular"
                        prop:value=move || weight_in.get()
                        on:input=move |ev| weight_in.set(event_target_value(&ev))
                    />
                </div>

                <div>
                    <label class="field-label">"น้ำหนักเป้าหมาย (กก.)"</label>
                    <input
                        type="number"
                        step="0.1"
                        class="input tabular"
                        prop:value=move || target_w_in.get()
                        on:input=move |ev| target_w_in.set(event_target_value(&ev))
                    />
                </div>

                <div>
                    <label class="field-label">"รอบเอว (ซม.)"</label>
                    <input
                        type="number"
                        class="input tabular"
                        prop:value=move || waist_in.get()
                        on:input=move |ev| waist_in.set(event_target_value(&ev))
                    />
                </div>
            </div>

            <div style="display:grid; grid-template-columns:repeat(auto-fit, minmax(260px, 1fr)); gap:0.75rem; margin-top:0.8rem;">
                <div>
                    <label class="field-label">"ระดับกิจกรรมในชีวิตประจำวัน"</label>
                    <select
                        class="select"
                        on:change=move |ev| activity_in.set(ActivityLevel::from_db_str(&event_target_value(&ev)))
                    >
                        {[
                            ActivityLevel::Sedentary,
                            ActivityLevel::Light,
                            ActivityLevel::Moderate,
                            ActivityLevel::Active,
                            ActivityLevel::VeryActive,
                        ]
                        .into_iter()
                        .map(|act| {
                            view! {
                                <option
                                    value=act.as_db_str()
                                    selected=move || activity_in.get() == act
                                >
                                    {act.label_th()}
                                </option>
                            }
                        })
                        .collect_view()}
                    </select>
                </div>

                <div>
                    <label class="field-label">"ความเร็วในการลดน้ำหนักที่ต้องการ"</label>
                    <select
                        class="select"
                        on:change=move |ev| {
                            let p = match event_target_value(&ev).as_str() {
                                "gentle" => PaceGoal::Gentle,
                                "focused" => PaceGoal::Focused,
                                _ => PaceGoal::Balanced,
                            };
                            pace_in.set(p);
                        }
                    >
                        <option value="gentle" selected=move || pace_in.get() == PaceGoal::Gentle>{PaceGoal::Gentle.label_th()}</option>
                        <option value="balanced" selected=move || pace_in.get() == PaceGoal::Balanced>{PaceGoal::Balanced.label_th()}</option>
                        <option value="focused" selected=move || pace_in.get() == PaceGoal::Focused>{PaceGoal::Focused.label_th()}</option>
                    </select>
                </div>
            </div>

            // สรุปผลการคำนวณแบบเรียลไทม์
            {move || {
                let plan = preview_plan.get();
                let pill_cls = format!("pill pill-{}", plan.bmi_assessment.tone);

                view! {
                    <div style="margin-top:1rem; padding:1rem; border-radius:16px; background:var(--mint-50); border:1px solid var(--mint-200);">
                        <div style="display:flex; justify-content:space-between; align-items:center; flex-wrap:wrap; gap:0.5rem; margin-bottom:0.65rem;">
                            <div style="font-weight:700; color:var(--mint-700);">"ผลวิเคราะห์แผนโภชนาการของคุณ:"</div>
                            <span class=pill_cls>
                                {format!("ดัชนีมวลกาย {:.1} • {}", plan.bmi_assessment.bmi, plan.bmi_assessment.category_th)}
                            </span>
                        </div>

                        <div style="display:grid; grid-template-columns:repeat(auto-fit, minmax(145px, 1fr)); gap:0.65rem; margin-bottom:0.65rem;">
                            <div style="background:#ffffff; padding:0.65rem; border-radius:11px; border:1px solid var(--border-soft);">
                                <div style="font-size:0.75rem; color:var(--ink-500);">"พลังงานพื้นฐาน (BMR)"</div>
                                <div class="tabular" style="font-size:1.1rem; font-weight:700;">{format!("{} แคล/วัน", plan.bmr_kcal)}</div>
                            </div>
                            <div style="background:#ffffff; padding:0.65rem; border-radius:11px; border:1px solid var(--border-soft);">
                                <div style="font-size:0.75rem; color:var(--ink-500);">"พลังงานที่ใช้จริง (TDEE)"</div>
                                <div class="tabular" style="font-size:1.1rem; font-weight:700;">{format!("{} แคล/วัน", plan.tdee_kcal)}</div>
                            </div>
                            <div style="background:#ffffff; padding:0.65rem; border-radius:11px; border:1px solid var(--mint-400);">
                                <div style="font-size:0.75rem; color:var(--mint-700); font-weight:600;">"เป้าหมายลดไขมันปลอดภัย"</div>
                                <div class="tabular" style="font-size:1.2rem; font-weight:700; color:var(--mint-700);">{format!("{} แคล/วัน", plan.daily_calorie_target)}</div>
                            </div>
                            <div style="background:#ffffff; padding:0.65rem; border-radius:11px; border:1px solid var(--border-soft);">
                                <div style="font-size:0.75rem; color:var(--ink-500);">"โปรตีนรักษากล้ามเนื้อ"</div>
                                <div class="tabular" style="font-size:1.1rem; font-weight:700; color:var(--protein-sky);">{format!("{} กรัม/วัน", plan.protein_target_g)}</div>
                            </div>
                        </div>

                        <div style="font-size:0.83rem; color:var(--ink-700);">
                            {plan.bmi_assessment.advice_th}
                            {plan.estimated_weeks.map(|w| format!(" • คาดว่าจะถึงน้ำหนักเป้าหมายอย่างปลอดภัยในประมาณ {} สัปดาห์", w)).unwrap_or_default()}
                        </div>

                        {plan.guardrail_note_th.map(|note| {
                            view! {
                                <div class="warn-banner" style="margin-top:0.6rem;">
                                    {note}
                                </div>
                            }
                        })}

                        <div style="margin-top:0.85rem;">
                            <button class="btn btn-primary" on:click=save_clinical_profile>
                                "✓ ใช้แผนโภชนาการนี้สำหรับโปรแกรม “หุ่นดี”"
                            </button>
                        </div>
                    </div>
                }
            }}
        </div>

        // ส่วนที่ 3: ตั้งค่าคีย์ Gemini เสริมสำหรับโหมดมือถือ (ไม่บังคับ) + ข้อควรระวังทางการแพทย์
        <div class="card">
            <h3 class="card-title" style="margin-bottom:0.35rem;">"🤖 ตั้งค่าคีย์ Gemini Cloud เสริม (สำหรับมือถือที่ไม่มี Gemini Nano ในตัว Chrome)"</h3>
            <p class="card-subtitle" style="margin-bottom:0.75rem;">
                "บน Chrome คอมพิวเตอร์ที่เปิดใช้ Built-in AI โปรแกรมจะคำนวณในเบราว์เซอร์ฟรีทันที ส่วนบนมือถือหากต้องการวิเคราะห์รูปภาพจริงผ่านคลาวด์ สามารถใส่คีย์ฟรีจาก Google AI Studio เก็บไว้เฉพาะในเครื่องคุณได้ที่นี่ครับ"
            </p>
            <div style="display:flex; gap:0.5rem; flex-wrap:wrap;">
                <input
                    type="password"
                    class="input"
                    style="flex:1; min-width:220px;"
                    placeholder="วางคีย์ AQ... หรือ AIza... (เก็บเฉพาะในเครื่องของคุณ ไม่ส่งขึ้นฐานข้อมูลสาธารณะ)"
                    prop:value=move || gemini_key_in.get()
                    on:input=move |ev| gemini_key_in.set(event_target_value(&ev))
                />
                <button
                    class="btn btn-soft"
                    on:click=move |_| {
                        save_personal_gemini_key(&gemini_key_in.get());
                        toast_msg.set(Some("บันทึกการตั้งค่าคีย์ Gemini ในเครื่องเรียบร้อยแล้ว!".to_string()));
                    }
                >
                    "บันทึกคีย์ในเครื่อง"
                </button>
            </div>

            <div style="margin-top:1rem; padding-top:0.8rem; border-top:1px solid var(--border-neutral); font-size:0.78rem; color:var(--ink-500);">
                "คำชี้แจงทางการแพทย์: โปรแกรม “หุ่นดี” ออกแบบตามหลักโภชนาการสำหรับผู้ใหญ่ที่มีสุขภาพทั่วไป ไม่ใช้ทดแทนการวินิจฉัยของแพทย์ ผู้ที่ตั้งครรภ์ ให้นมบุตร อายุต่ำกว่า 18 ปี มีโรคไตเรื้อรัง เบาหวานที่ใช้ยาอินซูลิน หรือภาวะการกินผิดปกติ ควรปรึกษาแพทย์หรือนักกำหนดอาหารวิชาชีพก่อนปรับลดพลังงาน"
            </div>
        </div>
    }
}
