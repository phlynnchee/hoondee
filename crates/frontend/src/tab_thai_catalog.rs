use crate::browser_apis::{generate_client_id, now_epoch_ms, today_ymd_local};
use hoondee_shared::{
    customize_thai_food, reconcile_macro_energy, thai_food_catalog, AppStateData, CookingMod,
    FavoriteMeal, FoodCategory, MealEntry, MealSlot, ProteinAddon, SweetnessLevel,
    ThaiFoodTemplate,
};
use leptos::*;

#[component]
pub fn ThaiCatalogTab(
    app_state: RwSignal<AppStateData>,
    active_tab: RwSignal<&'static str>,
    toast_msg: RwSignal<Option<String>>,
    trigger_cloud_sync: Callback<()>,
    delete_cloud_favorite: Callback<String>,
) -> impl IntoView {
    let catalog = thai_food_catalog();
    let search_q = create_rw_signal(String::new());
    let selected_cat: RwSignal<Option<FoodCategory>> = create_rw_signal(None);
    let meal_slot = create_rw_signal(MealSlot::Lunch);

    // สถานะตัวปรับแต่งอาหารตามสั่งไทย (Smart Thai Customizer)
    let picked_food: RwSignal<Option<ThaiFoodTemplate>> = create_rw_signal(catalog.first().cloned());
    let rice_scoops = create_rw_signal(1.5f64);
    let cooking_mod = create_rw_signal(CookingMod::WaterStirFryOrLessOil);
    let addon = create_rw_signal(ProteinAddon::None);
    let sweetness = create_rw_signal(SweetnessLevel::Quarter);
    let servings_mult = create_rw_signal(1.0f64);

    // ฟอร์มกรอกเมนูเองด่วน (พร้อมคำนวณแคลอรี่ตามสมการ Atwater 4P + 4C + 9F อัตโนมัติ)
    let custom_name = create_rw_signal(String::new());
    let custom_pro = create_rw_signal("24".to_string());
    let custom_carb = create_rw_signal("35".to_string());
    let custom_fat = create_rw_signal("9".to_string());
    let custom_cal = create_rw_signal("317".to_string());

    let recalc_custom_cal = move || {
        let p = custom_pro.get().parse::<f64>().unwrap_or(0.0).max(0.0);
        let c = custom_carb.get().parse::<f64>().unwrap_or(0.0).max(0.0);
        let f = custom_fat.get().parse::<f64>().unwrap_or(0.0).max(0.0);
        let kcal = (p * 4.0 + c * 4.0 + f * 9.0).round() as i32;
        custom_cal.set(kcal.to_string());
    };

    let filtered_foods = create_memo(move |_| {
        let q = search_q.get().trim().to_lowercase();
        let cat = selected_cat.get();
        thai_food_catalog()
            .into_iter()
            .filter(|f| {
                let cat_ok = cat.map(|c| f.category == c).unwrap_or(true);
                let q_ok = q.is_empty()
                    || f.name_th.to_lowercase().contains(&q)
                    || f.where_to_buy_th.to_lowercase().contains(&q)
                    || f.tags_th.to_lowercase().contains(&q);
                cat_ok && q_ok
            })
            .collect::<Vec<_>>()
    });

    view! {
        // ฟีเจอร์ 4: ชุดมื้อประจำกดซ้ำ 1 แตะ (1-Tap Favorites + ปุ่มลบรายการที่ไม่ใช้)
        <div class="card card-mint-tint">
            <div class="card-header" style="margin-bottom:0.55rem;">
                <div>
                    <h2 class="card-title">"⭐ ชุดมื้อประจำกดซ้ำ 1 แตะ"</h2>
                    <p class="card-subtitle">"แตะปุ่มเดียวบันทึกเมนูที่ทานบ่อยเข้าสมุดวันนี้ใน 1 วินาที"</p>
                </div>
            </div>

            {move || {
                let favs = app_state.get().favorites;
                if favs.is_empty() {
                    view! {
                        <div style="font-size:0.84rem; color:var(--ink-500);">
                            "ยังไม่มีมื้อประจำ — กดปุ่ม “⭐ เก็บเป็นมื้อประจำ” จากตัวปรับเมนูด้านล่างหรือจากรายการอาหารวันนี้ได้เลยครับ"
                        </div>
                    }.into_view()
                } else {
                    view! {
                        <div class="chip-row">
                            {favs
                                .into_iter()
                                .map(|fav| {
                                    let f_log = fav.clone();
                                    let fid_del = fav.client_fav_id.clone();
                                    view! {
                                        <div style="display:inline-flex; align-items:center; gap:0.2rem; background:#ffffff; border:1px solid var(--mint-200); border-radius:10px; padding:0.15rem 0.25rem;">
                                            <button
                                                class="btn btn-soft btn-sm"
                                                style="border:none; background:transparent;"
                                                on:click=move |_| {
                                                    let entry = MealEntry {
                                                        client_entry_id: generate_client_id("favlog"),
                                                        logged_date: today_ymd_local(),
                                                        meal_slot: meal_slot.get(),
                                                        title: f_log.title.clone(),
                                                        portion_label: f_log.portion_label.clone(),
                                                        calories: f_log.calories,
                                                        protein_g: f_log.protein_g,
                                                        carbs_g: f_log.carbs_g,
                                                        fat_g: f_log.fat_g,
                                                        sodium_mg: f_log.sodium_mg,
                                                        sugar_g: f_log.sugar_g,
                                                        source_kind: "favorite".to_string(),
                                                        items_breakdown: Vec::new(),
                                                        created_epoch_ms: now_epoch_ms(),
                                                    };
                                                    app_state.update(|st| st.meals.insert(0, entry));
                                                    toast_msg.set(Some(format!("บันทึก '{}' เรียบร้อยแล้ว!", f_log.title)));
                                                    trigger_cloud_sync.call(());
                                                }
                                            >
                                                {format!("+ {} ({} แคล)", fav.title, fav.calories)}
                                            </button>
                                            <button
                                                class="btn btn-sm"
                                                title="ลบมื้อประจำนี้"
                                                style="padding:0.15rem 0.4rem; background:transparent; color:var(--ink-500);"
                                                on:click=move |_| {
                                                    let id = fid_del.clone();
                                                    app_state.update(|st| st.favorites.retain(|x| x.client_fav_id != id));
                                                    delete_cloud_favorite.call(fid_del.clone());
                                                }
                                            >
                                                "×"
                                            </button>
                                        </div>
                                    }
                                })
                                .collect_view()}
                        </div>
                    }.into_view()
                }
            }}
        </div>

        // ตัวปรับอาหารไทยตามสั่งอัจฉริยะ (ทัพพี / ผัดน้ำ / ไข่ต้ม / ความหวาน + พิกัดสถานที่ซื้อ)
        {move || {
            let Some(food) = picked_food.get() else {
                return view! { <></> }.into_view();
            };
            let res = customize_thai_food(
                &food,
                rice_scoops.get(),
                cooking_mod.get(),
                addon.get(),
                sweetness.get(),
                servings_mult.get(),
            );
            let res_for_save = res.clone();
            let res_for_fav = res.clone();

            view! {
                <div class="card">
                    <div class="card-header">
                        <div>
                            <div style="display:flex; gap:0.4rem; flex-wrap:wrap; margin-bottom:0.35rem;">
                                <span class="pill pill-mint">"ตัวปรับสัดส่วนอาหารแลกเปลี่ยนไทย"</span>
                                <span class="pill pill-sky">{format!("📍 ซื้อได้ที่: {}", res.where_to_buy_th)}</span>
                            </div>
                            <h3 class="card-title">{format!("ปรับแต่งเมนู: {}", food.name_th)}</h3>
                            <p class="card-subtitle">{res.portion_label.clone()}</p>
                        </div>
                        <div style="text-align:right;">
                            <div class="tabular" style="font-size:1.35rem; font-weight:700; color:var(--mint-700);">
                                {format!("{} แคลอรี่", res.calories)}
                            </div>
                            <div class="tabular" style="font-size:0.79rem; color:var(--ink-500);">
                                {format!(
                                    "โปรตีน {:.1}g • คาร์บ {:.1}g • ไขมัน {:.1}g • น้ำตาล {:.1}g • โซเดียม {} มก.",
                                    res.protein_g, res.carbs_g, res.fat_g, res.sugar_g, res.sodium_mg
                                )}
                            </div>
                        </div>
                    </div>

                    <div style="display:flex; flex-direction:column; gap:0.75rem;">
                        <div>
                            <span class="field-label">"บันทึกเข้ามื้อ:"</span>
                            <div class="chip-row">
                                {MealSlot::all()
                                    .into_iter()
                                    .map(|s| {
                                        view! {
                                            <button
                                                class=move || if meal_slot.get() == s { "chip selected" } else { "chip" }
                                                on:click=move |_| meal_slot.set(s)
                                            >
                                                {s.label_th()}
                                            </button>
                                        }
                                    })
                                    .collect_view()}
                            </div>
                        </div>

                        {if food.base_rice_scoops > 0.0 {
                            view! {
                                <div>
                                    <span class="field-label">"ปริมาณข้าว / เส้น (1 ทัพพี = คาร์บ 18g • โปรตีน 2g ≈ 83 แคลอรี่):"</span>
                                    <div class="chip-row">
                                        {[0.5, 1.0, 1.5, 2.0, 3.0]
                                            .into_iter()
                                            .map(|sc| {
                                                view! {
                                                    <button
                                                        class=move || if (rice_scoops.get() - sc).abs() < 0.05 { "chip selected" } else { "chip" }
                                                        on:click=move |_| rice_scoops.set(sc)
                                                    >
                                                        {format!("{} ทัพพี", sc)}
                                                    </button>
                                                }
                                            })
                                            .collect_view()}
                                    </div>
                                </div>
                            }.into_view()
                        } else {
                            view! {
                                <div>
                                    <span class="field-label">{format!("จำนวน ({}):", food.default_unit_th)}</span>
                                    <div class="chip-row">
                                        {[0.5, 1.0, 1.5, 2.0]
                                            .into_iter()
                                            .map(|m| {
                                                view! {
                                                    <button
                                                        class=move || if (servings_mult.get() - m).abs() < 0.05 { "chip selected" } else { "chip" }
                                                        on:click=move |_| servings_mult.set(m)
                                                    >
                                                        {format!("{} เท่า", m)}
                                                    </button>
                                                }
                                            })
                                            .collect_view()}
                                    </div>
                                </div>
                            }.into_view()
                        }}

                        {if food.supports_cooking_mod {
                            view! {
                                <div>
                                    <span class="field-label">"วิธีปรุงน้ำมัน / กะทิ:"</span>
                                    <div class="chip-row">
                                        {[CookingMod::WaterStirFryOrLessOil, CookingMod::Normal, CookingMod::ExtraCrispyOrCreamy]
                                            .into_iter()
                                            .map(|cm| {
                                                view! {
                                                    <button
                                                        class=move || if cooking_mod.get() == cm { "chip selected" } else { "chip" }
                                                        on:click=move |_| cooking_mod.set(cm)
                                                    >
                                                        {cm.label_th()}
                                                    </button>
                                                }
                                            })
                                            .collect_view()}
                                    </div>
                                </div>
                            }.into_view()
                        } else {
                            view! { <></> }.into_view()
                        }}

                        {if food.is_sweet_drink {
                            view! {
                                <div>
                                    <span class="field-label">"ระดับความหวานเครื่องดื่ม:"</span>
                                    <div class="chip-row">
                                        {[SweetnessLevel::Zero, SweetnessLevel::Quarter, SweetnessLevel::Half, SweetnessLevel::Normal100]
                                            .into_iter()
                                            .map(|sw| {
                                                view! {
                                                    <button
                                                        class=move || if sweetness.get() == sw { "chip selected" } else { "chip" }
                                                        on:click=move |_| sweetness.set(sw)
                                                    >
                                                        {sw.label_th()}
                                                    </button>
                                                }
                                            })
                                            .collect_view()}
                                    </div>
                                </div>
                            }.into_view()
                        } else {
                            view! {
                                <div>
                                    <span class="field-label">"เพิ่มโปรตีนเสริมในจาน:"</span>
                                    <div class="chip-row">
                                        {[ProteinAddon::None, ProteinAddon::BoiledEgg, ProteinAddon::FriedEgg, ProteinAddon::ExtraChickenBreast]
                                            .into_iter()
                                            .map(|ad| {
                                                view! {
                                                    <button
                                                        class=move || if addon.get() == ad { "chip selected" } else { "chip" }
                                                        on:click=move |_| addon.set(ad)
                                                    >
                                                        {ad.label_th()}
                                                    </button>
                                                }
                                            })
                                            .collect_view()}
                                    </div>
                                </div>
                            }.into_view()
                        }}

                        <div style="display:flex; gap:0.5rem; flex-wrap:wrap; padding-top:0.35rem;">
                            <button
                                class="btn btn-primary"
                                on:click=move |_| {
                                    let entry = MealEntry {
                                        client_entry_id: generate_client_id("th"),
                                        logged_date: today_ymd_local(),
                                        meal_slot: meal_slot.get(),
                                        title: res_for_save.display_title.clone(),
                                        portion_label: format!("{} • 📍 {}", res_for_save.portion_label, res_for_save.where_to_buy_th),
                                        calories: res_for_save.calories,
                                        protein_g: res_for_save.protein_g,
                                        carbs_g: res_for_save.carbs_g,
                                        fat_g: res_for_save.fat_g,
                                        sodium_mg: res_for_save.sodium_mg,
                                        sugar_g: res_for_save.sugar_g,
                                        source_kind: "thai_db".to_string(),
                                        items_breakdown: res_for_save.breakdown.clone(),
                                        created_epoch_ms: now_epoch_ms(),
                                    };
                                    app_state.update(|st| st.meals.insert(0, entry));
                                    toast_msg.set(Some("บันทึกรายการอาหารลงสมุดวันนี้เรียบร้อยแล้ว!".to_string()));
                                    trigger_cloud_sync.call(());
                                    active_tab.set("dashboard");
                                }
                            >
                                "✓ บันทึกลงมื้อวันนี้"
                            </button>

                            <button
                                class="btn btn-outline"
                                on:click=move |_| {
                                    let fav = FavoriteMeal {
                                        client_fav_id: generate_client_id("fav"),
                                        title: res_for_fav.display_title.clone(),
                                        portion_label: res_for_fav.portion_label.clone(),
                                        calories: res_for_fav.calories,
                                        protein_g: res_for_fav.protein_g,
                                        carbs_g: res_for_fav.carbs_g,
                                        fat_g: res_for_fav.fat_g,
                                        sodium_mg: res_for_fav.sodium_mg,
                                        sugar_g: res_for_fav.sugar_g,
                                    };
                                    app_state.update(|st| {
                                        if !st.favorites.iter().any(|x| x.title == fav.title && x.calories == fav.calories) {
                                            st.favorites.insert(0, fav);
                                        }
                                    });
                                    toast_msg.set(Some("⭐ เก็บเข้าชุดมื้อประจำ 1 แตะเรียบร้อยแล้ว!".to_string()));
                                    trigger_cloud_sync.call(());
                                }
                            >
                                "⭐ เก็บเป็นมื้อประจำ"
                            </button>
                        </div>
                    </div>
                </div>
            }.into_view()
        }}

        // คลังค้นหาอาหารควบคุมน้ำหนัก 45+ เมนู พร้อมพิกัดสถานที่ซื้อชัดเจน
        <div class="card">
            <div class="card-header">
                <div>
                    <h3 class="card-title">"🍲 คลังเมนูควบคุมน้ำหนักพร้อมสถานที่ซื้อ (45+ เมนูมาตรฐาน)"</h3>
                    <p class="card-subtitle">"ค้นหาได้ทั้งชื่อเมนูและชื่อร้าน เช่น 7-Eleven, Tops, Lotus's, ฟู้ดคอร์ท, ตามสั่ง, ตลาดนัด"</p>
                </div>
                <button class="btn btn-soft btn-sm" on:click=move |_| active_tab.set("dashboard")>
                    "✨ ให้ Gemini คิดเมนูใหม่ + สถานที่ขาย →"
                </button>
            </div>

            <div style="margin-bottom:0.75rem;">
                <input
                    type="text"
                    class="input"
                    placeholder="ค้นหาเมนูหรือสถานที่ซื้อ เช่น 7-Eleven, แซลมอน, เมี่ยงปลาเผา, ตามสั่ง, Tops, ชาบู..."
                    prop:value=move || search_q.get()
                    on:input=move |ev| search_q.set(event_target_value(&ev))
                />
            </div>

            <div class="chip-row" style="margin-bottom:0.9rem;">
                <button
                    class=move || if selected_cat.get().is_none() { "chip selected" } else { "chip" }
                    on:click=move |_| selected_cat.set(None)
                >
                    "ทั้งหมด"
                </button>
                {FoodCategory::all()
                    .into_iter()
                    .map(|cat| {
                        view! {
                            <button
                                class=move || if selected_cat.get() == Some(cat) { "chip selected" } else { "chip" }
                                on:click=move |_| selected_cat.set(Some(cat))
                            >
                                {cat.label_th()}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>

            <div style="display:flex; flex-direction:column; gap:0.55rem; max-height:460px; overflow-y:auto;">
                {move || {
                    filtered_foods
                        .get()
                        .into_iter()
                        .map(|f| {
                            let f_pick = f.clone();
                            view! {
                                <div class="meal-row">
                                    <div style="min-width:0;">
                                        <div style="font-weight:700; font-size:0.93rem; color:var(--ink-900);">
                                            {f.name_th}
                                        </div>
                                        <div style="font-size:0.78rem; font-weight:600; color:var(--mint-700); margin-top:0.1rem;">
                                            {format!("📍 ซื้อได้ที่: {}", f.where_to_buy_th)}
                                        </div>
                                        <div class="tabular" style="font-size:0.79rem; color:var(--ink-500); margin-top:0.1rem;">
                                            {format!(
                                                "{} แคล • โปรตีน {:.1}g • คาร์บ {:.1}g • ไขมัน {:.1}g • โซเดียม {} มก.",
                                                f.calories, f.protein_g, f.carbs_g, f.fat_g, f.sodium_mg
                                            )}
                                        </div>
                                    </div>
                                    <button
                                        class="btn btn-soft btn-sm"
                                        style="flex-shrink:0;"
                                        on:click=move |_| {
                                            if f_pick.base_rice_scoops > 0.0 {
                                                rice_scoops.set(f_pick.base_rice_scoops);
                                            }
                                            servings_mult.set(1.0);
                                            addon.set(ProteinAddon::None);
                                            picked_food.set(Some(f_pick.clone()));
                                        }
                                    >
                                        "เลือกปรับสัดส่วน"
                                    </button>
                                </div>
                            }
                        })
                        .collect_view()
                }}
            </div>
        </div>

        // กรอกเมนูทำเองด่วน (ครบทั้ง โปรตีน คาร์โบไฮเดรต ไขมัน และแคลอรี่สมดุล Atwater)
        <div class="card">
            <h3 class="card-title" style="margin-bottom:0.25rem;">"✏️ บันทึกเมนูทำเองด่วน (คำนวณแคลอรี่จากโปรตีน/คาร์บ/ไขมันอัตโนมัติ)"</h3>
            <p class="card-subtitle" style="margin-bottom:0.75rem;">"ระบบคำนวณพลังงานตามหลักโภชนาการ (โปรตีน 4 + คาร์โบไฮเดรต 4 + ไขมัน 9 แคลอรี่/กรัม)"</p>
            <div style="display:grid; grid-template-columns:repeat(auto-fit, minmax(135px, 1fr)); gap:0.65rem; align-items:end;">
                <div style="grid-column: span 2;">
                    <label class="field-label">"ชื่อเมนูอาหาร"</label>
                    <input
                        type="text"
                        class="input"
                        placeholder="เช่น ข้าวผัดปลาทูทำเอง"
                        prop:value=move || custom_name.get()
                        on:input=move |ev| custom_name.set(event_target_value(&ev))
                    />
                </div>
                <div>
                    <label class="field-label">"โปรตีน (กรัม)"</label>
                    <input
                        type="number"
                        step="0.5"
                        class="input tabular"
                        prop:value=move || custom_pro.get()
                        on:input=move |ev| {
                            custom_pro.set(event_target_value(&ev));
                            recalc_custom_cal();
                        }
                    />
                </div>
                <div>
                    <label class="field-label">"คาร์โบไฮเดรต (กรัม)"</label>
                    <input
                        type="number"
                        step="0.5"
                        class="input tabular"
                        prop:value=move || custom_carb.get()
                        on:input=move |ev| {
                            custom_carb.set(event_target_value(&ev));
                            recalc_custom_cal();
                        }
                    />
                </div>
                <div>
                    <label class="field-label">"ไขมัน (กรัม)"</label>
                    <input
                        type="number"
                        step="0.5"
                        class="input tabular"
                        prop:value=move || custom_fat.get()
                        on:input=move |ev| {
                            custom_fat.set(event_target_value(&ev));
                            recalc_custom_cal();
                        }
                    />
                </div>
                <div>
                    <label class="field-label">"แคลอรี่รวม"</label>
                    <input
                        type="number"
                        class="input tabular"
                        prop:value=move || custom_cal.get()
                        on:input=move |ev| custom_cal.set(event_target_value(&ev))
                    />
                </div>
                <button
                    class="btn btn-primary"
                    on:click=move |_| {
                        let name = custom_name.get().trim().to_string();
                        if name.is_empty() {
                            toast_msg.set(Some("กรุณากรอกชื่อเมนูอาหารก่อนครับ".to_string()));
                            return;
                        }
                        let raw_cal: i32 = custom_cal.get().parse::<i32>().unwrap_or(300).max(0);
                        let pro: f64 = custom_pro.get().parse::<f64>().unwrap_or(15.0).max(0.0);
                        let carb: f64 = custom_carb.get().parse::<f64>().unwrap_or(30.0).max(0.0);
                        let fat: f64 = custom_fat.get().parse::<f64>().unwrap_or(8.0).max(0.0);
                        let (cal, fp, fc, ff, sod, sug) = reconcile_macro_energy(raw_cal, pro, carb, fat, 450, (carb * 0.12).min(carb));

                        let entry = MealEntry {
                            client_entry_id: generate_client_id("manual"),
                            logged_date: today_ymd_local(),
                            meal_slot: meal_slot.get(),
                            title: name,
                            portion_label: "กรอกข้อมูลโภชนาการเอง".to_string(),
                            calories: cal,
                            protein_g: fp,
                            carbs_g: fc,
                            fat_g: ff,
                            sodium_mg: sod,
                            sugar_g: sug,
                            source_kind: "manual".to_string(),
                            items_breakdown: Vec::new(),
                            created_epoch_ms: now_epoch_ms(),
                        };
                        app_state.update(|st| st.meals.insert(0, entry));
                        custom_name.set(String::new());
                        toast_msg.set(Some("บันทึกเมนูทำเองเรียบร้อยแล้ว!".to_string()));
                        trigger_cloud_sync.call(());
                        active_tab.set("dashboard");
                    }
                >
                    "+ บันทึกทันที"
                </button>
            </div>
        </div>
    }
}
