use crate::browser_apis::today_ymd_local;
use hoondee_shared::{
    assess_waist_to_height, compute_ewma_weight_trend, AppStateData, DailyMetric,
};
use leptos::*;

#[component]
pub fn ProgressTab(
    app_state: RwSignal<AppStateData>,
    toast_msg: RwSignal<Option<String>>,
    trigger_cloud_sync: Callback<()>,
) -> impl IntoView {
    let init_p = app_state.get_untracked().profile;
    let date_in = create_rw_signal(today_ymd_local());
    let weight_in = create_rw_signal(format!("{:.1}", init_p.current_weight_kg));
    let waist_in = create_rw_signal(
        init_p
            .waist_cm
            .map(|w| format!("{:.1}", w))
            .unwrap_or_else(|| "80.0".to_string()),
    );
    let clothes_in = create_rw_signal("สบายพอดีตัว".to_string());
    let hunger_in = create_rw_signal(3u8);
    let mood_in = create_rw_signal(String::new());

    let trend_series = create_memo(move |_| {
        let st = app_state.get();
        let mut pts: Vec<(String, f64)> = st
            .metrics
            .iter()
            .filter_map(|m| m.weight_kg.map(|w| (m.metric_date.clone(), w)))
            .collect();
        if pts.is_empty() {
            pts.push((today_ymd_local(), st.profile.current_weight_kg));
        }
        compute_ewma_weight_trend(&pts)
    });

    let save_checkin = move |_| {
        let Ok(w_val) = weight_in.get().trim().parse::<f64>() else {
            toast_msg.set(Some("กรุณากรอกน้ำหนักตัวเป็นตัวเลข เช่น 64.5".to_string()));
            return;
        };
        if !(25.0..=300.0).contains(&w_val) {
            toast_msg.set(Some("กรุณากรอกน้ำหนักในช่วง 25–300 กิโลกรัมครับ".to_string()));
            return;
        }
        let waist_opt = waist_in
            .get()
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| (35.0..=220.0).contains(v));
        let dt = date_in.get();

        app_state.update(|st| {
            st.profile.current_weight_kg = w_val;
            if let Some(ws) = waist_opt {
                st.profile.waist_cm = Some(ws);
            }
            if let Some(existing) = st.metrics.iter_mut().find(|d| d.metric_date == dt) {
                existing.weight_kg = Some(w_val);
                existing.waist_cm = waist_opt.or(existing.waist_cm);
                existing.clothes_fit = Some(clothes_in.get());
                existing.hunger_level = Some(hunger_in.get());
                if !mood_in.get().trim().is_empty() {
                    existing.mood_note = Some(mood_in.get().trim().to_string());
                }
            } else {
                st.metrics.push(DailyMetric {
                    metric_date: dt,
                    water_glasses: 0,
                    weight_kg: Some(w_val),
                    waist_cm: waist_opt,
                    clothes_fit: Some(clothes_in.get()),
                    hunger_level: Some(hunger_in.get()),
                    mood_note: if mood_in.get().trim().is_empty() {
                        None
                    } else {
                        Some(mood_in.get().trim().to_string())
                    },
                    fasting_hours: None,
                });
            }
            st.metrics.sort_by(|a, b| a.metric_date.cmp(&b.metric_date));
        });

        mood_in.set(String::new());
        toast_msg.set(Some("บันทึกน้ำหนัก รอบเอว และความรู้สึกเรียบร้อยแล้ว!".to_string()));
        trigger_cloud_sync.call(());
    };

    view! {
        // กราฟเส้นแนวโน้มน้ำหนักจริง EWMA 7 วัน
        <div class="card">
            <div class="card-header">
                <div>
                    <h2 class="card-title">"📈 กราฟน้ำหนักชั่งจริง เทียบกับ เส้นแนวโน้มไขมันจริง (EWMA)"</h2>
                    <p class="card-subtitle">
                        "เส้นสีเขียวมิ้นต์ช่วยกรองการแกว่งของน้ำและโซเดียมออก ทำให้เห็นผลลดไขมันที่แท้จริงไม่เสียกำลังใจ"
                    </p>
                </div>
                {move || {
                    let series = trend_series.get();
                    if let (Some(first), Some(last)) = (series.first(), series.last()) {
                        let diff = last.trend_weight_kg - first.trend_weight_kg;
                        view! {
                            <span class="pill pill-mint tabular">
                                {format!("แนวโน้มสะสม {:+.2} กก. • ล่าสุด {:.2} กก.", diff, last.trend_weight_kg)}
                            </span>
                        }.into_view()
                    } else {
                        view! { <></> }.into_view()
                    }
                }}
            </div>

            {move || {
                let pts = trend_series.get();
                let min_w = pts
                    .iter()
                    .map(|p| p.raw_weight_kg.min(p.trend_weight_kg))
                    .fold(f64::INFINITY, f64::min)
                    - 0.8;
                let max_w = pts
                    .iter()
                    .map(|p| p.raw_weight_kg.max(p.trend_weight_kg))
                    .fold(f64::NEG_INFINITY, f64::max)
                    + 0.8;
                let span = (max_w - min_w).max(1.5);

                let w_svg = 620.0;
                let h_svg = 210.0;
                let pad_x = 46.0;
                let pad_y = 24.0;
                let plot_w = w_svg - pad_x * 2.0;
                let plot_h = h_svg - pad_y * 2.0;

                let n = pts.len();
                let x_of = |i: usize| -> f64 {
                    if n <= 1 {
                        w_svg / 2.0
                    } else {
                        pad_x + (i as f64) * (plot_w / ((n - 1) as f64))
                    }
                };
                let y_of = |val: f64| -> f64 {
                    pad_y + plot_h - (((val - min_w) / span) * plot_h)
                };

                let trend_path = pts
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let cmd = if i == 0 { "M" } else { "L" };
                        format!("{} {:.1} {:.1}", cmd, x_of(i), y_of(p.trend_weight_kg))
                    })
                    .collect::<Vec<_>>()
                    .join(" ");

                view! {
                    <div style="width:100%; overflow-x:auto;">
                        <svg viewBox="0 0 620 210" style="width:100%; height:auto; min-width:300px; background:#f8fcfb; border-radius:14px; border:1px solid var(--border-soft);">
                            <line x1=pad_x y1=pad_y x2={w_svg - pad_x} y2=pad_y stroke="#e2e8f0" stroke-dasharray="4 4" />
                            <line x1=pad_x y1={pad_y + plot_h / 2.0} x2={w_svg - pad_x} y2={pad_y + plot_h / 2.0} stroke="#e2e8f0" stroke-dasharray="4 4" />
                            <line x1=pad_x y1={pad_y + plot_h} x2={w_svg - pad_x} y2={pad_y + plot_h} stroke="#cbd5e1" />

                            <text x="8" y={pad_y + 5.0} font-size="12" fill="#64748b">{format!("{:.1}", max_w)}</text>
                            <text x="8" y={pad_y + plot_h} font-size="12" fill="#64748b">{format!("{:.1}", min_w)}</text>

                            // เส้นแนวโน้ม EWMA สีเขียวมิ้นต์
                            {if n >= 2 {
                                view! {
                                    <path d=trend_path fill="none" stroke="#0d9488" stroke-width="3.5" stroke-linecap="round" />
                                }.into_view()
                            } else {
                                view! { <></> }.into_view()
                            }}

                            // จุดน้ำหนักชั่งจริงรายวัน
                            {pts.iter()
                                .enumerate()
                                .map(|(i, p)| {
                                    let cx = x_of(i);
                                    let cy_raw = y_of(p.raw_weight_kg);
                                    let cy_tr = y_of(p.trend_weight_kg);
                                    view! {
                                        <g>
                                            <line x1=cx y1=cy_raw x2=cx y2=cy_tr stroke="#99f6e4" stroke-width="1.5" />
                                            <circle cx=cx cy=cy_raw r="4.5" fill="#94a3b8" />
                                            <circle cx=cx cy=cy_tr r="5" fill="#0d9488" stroke="#ffffff" stroke-width="1.5" />
                                        </g>
                                    }
                                })
                                .collect_view()}
                        </svg>
                    </div>
                    <div style="display:flex; gap:1rem; flex-wrap:wrap; font-size:0.8rem; color:var(--ink-500); margin-top:0.5rem;">
                        <span>"● จุดสีเทา = น้ำหนักบนตาชั่งรายวัน (รวมน้ำและอาหารในท้อง)"</span>
                        <span style="color:var(--mint-700); font-weight:600;">"● เส้นสีเขียวมิ้นต์ = แนวโน้มน้ำหนักจริง 7 วัน (EWMA)"</span>
                    </div>
                }
            }}
        </div>

        // ฟีเจอร์ 6: บันทึกน้ำหนัก รอบเอว ความพอดีของเสื้อผ้า & ความอิ่ม
        <div class="card">
            <div class="card-header">
                <div>
                    <h3 class="card-title">"📏 บันทึกน้ำหนัก รอบเอว & ความพอดีของเสื้อผ้า"</h3>
                    <p class="card-subtitle">"หลายสัปดาห์น้ำหนักนิ่งแต่มวลไขมันลดลงและกางเกงหลวมขึ้น บันทึกควบคู่กันจะเห็นผลชัดที่สุดครับ"</p>
                </div>
            </div>

            <div style="display:grid; grid-template-columns:repeat(auto-fit, minmax(175px, 1fr)); gap:0.75rem;">
                <div>
                    <label class="field-label">"วันที่บันทึก"</label>
                    <input
                        type="date"
                        class="input tabular"
                        prop:value=move || date_in.get()
                        on:input=move |ev| date_in.set(event_target_value(&ev))
                    />
                </div>
                <div>
                    <label class="field-label">"น้ำหนักชั่งเช้านี้ (กก.)"</label>
                    <input
                        type="number"
                        step="0.1"
                        class="input tabular"
                        prop:value=move || weight_in.get()
                        on:input=move |ev| weight_in.set(event_target_value(&ev))
                    />
                </div>
                <div>
                    <label class="field-label">"รอบเอวระดับสะดือ (ซม.)"</label>
                    <input
                        type="number"
                        step="0.5"
                        class="input tabular"
                        prop:value=move || waist_in.get()
                        on:input=move |ev| waist_in.set(event_target_value(&ev))
                    />
                </div>
                <div>
                    <label class="field-label">"ความรู้สึกเวลาใส่เสื้อผ้า"</label>
                    <select
                        class="select"
                        on:change=move |ev| clothes_in.set(event_target_value(&ev))
                    >
                        <option value="หลวมขึ้นชัดเจน คล่องตัว">"หลวมขึ้นชัดเจน คล่องตัว"</option>
                        <option value="สบายพอดีตัว" selected=true>"สบายพอดีตัว"</option>
                        <option value="รู้สึกตึงหรือบวมน้ำเล็กน้อย">"รู้สึกตึงหรือบวมน้ำเล็กน้อย"</option>
                    </select>
                </div>
            </div>

            <div style="display:grid; grid-template-columns:repeat(auto-fit, minmax(220px, 1fr)); gap:0.75rem; margin-top:0.75rem; align-items:end;">
                <div>
                    <label class="field-label">
                        {move || format!("ระดับความอิ่มสบายท้องวันนี้ ({}/5 • 3 คืออิ่มพอดีไม่โหย):", hunger_in.get())}
                    </label>
                    <input
                        type="range"
                        min="1"
                        max="5"
                        style="width:100%; accent-color:#0d9488;"
                        prop:value=move || hunger_in.get().to_string()
                        on:input=move |ev| {
                            if let Ok(v) = event_target_value(&ev).parse::<u8>() {
                                hunger_in.set(v);
                            }
                        }
                    />
                </div>
                <div>
                    <label class="field-label">"บันทึกความรู้สึกสั้นๆ (ไม่บังคับ)"</label>
                    <input
                        type="text"
                        class="input"
                        placeholder="เช่น นอนหลับดี เดินครบ 8,000 ก้าว..."
                        prop:value=move || mood_in.get()
                        on:input=move |ev| mood_in.set(event_target_value(&ev))
                    />
                </div>
                <button class="btn btn-primary" on:click=save_checkin>
                    "✓ บันทึกสัดส่วนวันนี้"
                </button>
            </div>

            {move || {
                let p = app_state.get().profile;
                let (_, advice_opt) = assess_waist_to_height(p.waist_cm, p.height_cm);
                if let Some(adv) = advice_opt {
                    view! {
                        <div class="tip-banner" style="margin-top:0.85rem;">
                            {format!("🩺 ประเมินรอบเอวต่อส่วนสูง: {}", adv)}
                        </div>
                    }.into_view()
                } else {
                    view! { <></> }.into_view()
                }
            }}
        </div>

        // ประวัติการบันทึกย้อนหลัง
        <div class="card">
            <h3 class="card-title" style="margin-bottom:0.7rem;">"🗂️ ประวัติน้ำหนักและสัดส่วนล่าสุด"</h3>
            {move || {
                let mut rows = app_state
                    .get()
                    .metrics
                    .into_iter()
                    .filter(|d| d.weight_kg.is_some() || d.waist_cm.is_some())
                    .collect::<Vec<_>>();
                rows.reverse();

                if rows.is_empty() {
                    view! {
                        <div style="font-size:0.86rem; color:var(--ink-500);">
                            "ยังไม่มีประวัติการชั่งน้ำหนัก ลองบันทึกค่าน้ำหนักแรกของคุณด้านบนเพื่อเริ่มสร้างกราฟแนวโน้มครับ"
                        </div>
                    }.into_view()
                } else {
                    view! {
                        <div style="display:flex; flex-direction:column; gap:0.5rem;">
                            {rows
                                .into_iter()
                                .take(14)
                                .map(|r| {
                                    let w_txt = r.weight_kg.map(|w| format!("{:.1} กก.", w)).unwrap_or_else(|| "-".to_string());
                                    let ws_txt = r.waist_cm.map(|w| format!(" • รอบเอว {:.1} ซม.", w)).unwrap_or_default();
                                    let fit_txt = r.clothes_fit.map(|c| format!(" • {}", c)).unwrap_or_default();
                                    view! {
                                        <div class="meal-row">
                                            <div>
                                                <span style="font-weight:700;" class="tabular">{r.metric_date}</span>
                                                <span style="font-size:0.83rem; color:var(--ink-500);">{fit_txt}</span>
                                            </div>
                                            <div class="tabular" style="font-weight:700; color:var(--mint-700);">
                                                {format!("{}{}", w_txt, ws_txt)}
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
