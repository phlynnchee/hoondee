mod browser_apis;
mod supabase_client;
mod tab_ai_scanner;
mod tab_dashboard;
mod tab_plan_account;
mod tab_progress;
mod tab_thai_catalog;

use browser_apis::{
    load_app_state, load_auth_session, now_epoch_ms, register_pwa_service_worker, save_app_state,
    AuthSession,
};
use gloo_timers::callback::Interval;
use hoondee_shared::{AppStateData, PublicRuntimeConfig};
use leptos::*;
use supabase_client::{
    delete_favorite_on_supabase, delete_meal_on_supabase, sync_state_with_supabase,
    FALLBACK_SUPABASE_ANON_KEY, FALLBACK_SUPABASE_URL,
};
use tab_ai_scanner::AiScannerTab;
use tab_dashboard::DashboardTab;
use tab_plan_account::PlanAndAccountTab;
use tab_progress::ProgressTab;
use tab_thai_catalog::ThaiCatalogTab;

fn main() {
    register_pwa_service_worker();
    mount_to_body(|| view! { <HoondeeApp /> });
}

#[component]
fn HoondeeApp() -> impl IntoView {
    let app_state: RwSignal<AppStateData> = create_rw_signal(load_app_state());
    let auth_session: RwSignal<Option<AuthSession>> = create_rw_signal(load_auth_session());
    let active_tab: RwSignal<&'static str> = create_rw_signal("dashboard");
    let toast_msg: RwSignal<Option<String>> = create_rw_signal(None);
    let (is_syncing, set_is_syncing) = create_signal(false);
    let (now_tick_ms, set_now_tick_ms) = create_signal(now_epoch_ms());
    let (supabase_cfg, set_supabase_cfg) = create_signal((
        FALLBACK_SUPABASE_URL.to_string(),
        FALLBACK_SUPABASE_ANON_KEY.to_string(),
    ));

    // บันทึกสถานะลง LocalStorage อัตโนมัติทุกครั้งที่ข้อมูลเปลี่ยน (รองรับ Guest Mode ทันที)
    create_effect(move |_| {
        let current = app_state.get();
        save_app_state(&current);
    });

    // นาฬิกาอัปเดตตัวจับเวลาพักท้อง (IF) ทุก 1 วินาที
    let interval = Interval::new(1_000, move || {
        set_now_tick_ms.set(now_epoch_ms());
    });
    std::mem::forget(interval);

    // โหลดค่า Runtime Config จากเซิร์ฟเวอร์ Rust Axum (/api/config)
    spawn_local(async move {
        if let Ok(resp) = gloo_net::http::Request::get("/api/config").send().await {
            if let Ok(cfg) = resp.json::<PublicRuntimeConfig>().await {
                if !cfg.supabase_url.is_empty() && !cfg.supabase_anon_key.is_empty() {
                    set_supabase_cfg.set((cfg.supabase_url, cfg.supabase_anon_key));
                }
            }
        }
    });

    // Callback ซิงก์ข้อมูลกับ Supabase Cloud (ทำงานเมื่อผู้ใช้ล็อกอินแล้ว)
    let trigger_cloud_sync = Callback::new(move |_: ()| {
        let Some(sess) = auth_session.get_untracked() else {
            return;
        };
        if is_syncing.get_untracked() {
            return;
        }
        let (url, anon) = supabase_cfg.get_untracked();
        let snapshot = app_state.get_untracked();
        set_is_syncing.set(true);

        spawn_local(async move {
            match sync_state_with_supabase(&url, &anon, &sess, &snapshot).await {
                Ok((merged, maybe_new_sess)) => {
                    if let Some(renewed) = maybe_new_sess {
                        auth_session.set(Some(renewed));
                    }
                    app_state.set(merged);
                }
                Err(err) => {
                    toast_msg.set(Some(err));
                }
            }
            set_is_syncing.set(false);
        });
    });

    let delete_cloud_meal = Callback::new(move |entry_id: String| {
        let Some(sess) = auth_session.get_untracked() else {
            return;
        };
        let (url, anon) = supabase_cfg.get_untracked();
        spawn_local(async move {
            delete_meal_on_supabase(&url, &anon, &sess, &entry_id).await;
        });
    });

    let delete_cloud_favorite = Callback::new(move |fav_id: String| {
        let Some(sess) = auth_session.get_untracked() else {
            return;
        };
        let (url, anon) = supabase_cfg.get_untracked();
        spawn_local(async move {
            delete_favorite_on_supabase(&url, &anon, &sess, &fav_id).await;
        });
    });

    // หากเปิดเว็บมาแล้วมีเซสชันล็อกอินค้างอยู่ ให้ดึงข้อมูลล่าสุดจาก Cloud ทันที
    if auth_session.get_untracked().is_some() {
        trigger_cloud_sync.call(());
    }

    let nav_items: [(&'static str, &'static str, &'static str); 5] = [
        ("dashboard", "🌿", "หน้าหลักวันนี้"),
        ("ai", "📸", "วิเคราะห์รูป & เสียง"),
        ("catalog", "🍲", "อาหารไทย & มื้อประจำ"),
        ("progress", "📈", "แนวโน้ม & สัดส่วน"),
        ("plan", "☁️", "แผนของฉัน & บัญชี"),
    ];

    view! {
        <div class="app-shell">
            // Top Mint Header
            <header class="top-bar">
                <div class="top-bar-inner">
                    <div class="brand-group" style="cursor:pointer;" on:click=move |_| active_tab.set("dashboard")>
                        <div class="brand-logo">"ห"</div>
                        <div>
                            <div class="brand-title">"หุ่นดี"</div>
                            <div class="brand-sub">"โภชนาการคลินิก • วิเคราะห์อาหารด้วย Gemini • Rust 100%"</div>
                        </div>
                    </div>

                    <div class="status-pills">
                        {move || {
                            if let Some(sess) = auth_session.get() {
                                view! {
                                    <button
                                        class="pill pill-mint"
                                        style="cursor:pointer;"
                                        on:click=move |_| active_tab.set("plan")
                                    >
                                        {move || if is_syncing.get() {
                                            "🔄 กำลังซิงก์คลาวด์...".to_string()
                                        } else {
                                            format!("☁️ ซิงก์แล้ว: {}", sess.email)
                                        }}
                                    </button>
                                }.into_view()
                            } else {
                                view! {
                                    <button
                                        class="pill pill-sky"
                                        style="cursor:pointer;"
                                        on:click=move |_| active_tab.set("plan")
                                    >
                                        "✨ โหมดทดลองใช้ทันที (กดเพื่อซิงก์ข้ามเครื่อง)"
                                    </button>
                                }.into_view()
                            }
                        }}
                    </div>
                </div>
            </header>

            // Toast Notification
            {move || {
                if let Some(msg) = toast_msg.get() {
                    view! {
                        <div style="max-width:1180px; width:100%; margin:0.65rem auto 0; padding:0 1rem;">
                            <div
                                class="tip-banner"
                                style="display:flex; align-items:center; justify-content:space-between; gap:0.75rem; font-weight:600; box-shadow:var(--shadow-card);"
                            >
                                <span>{msg}</span>
                                <button
                                    class="btn btn-outline btn-sm"
                                    on:click=move |_| toast_msg.set(None)
                                >
                                    "รับทราบ"
                                </button>
                            </div>
                        </div>
                    }.into_view()
                } else {
                    view! { <></> }.into_view()
                }
            }}

            // Main Responsive Workspace
            <div class="workspace-wrap">
                // Desktop Side Navigation
                <aside class="side-nav">
                    {nav_items
                        .into_iter()
                        .map(|(id, icon, label)| {
                            view! {
                                <button
                                    class=move || if active_tab.get() == id { "nav-btn active" } else { "nav-btn" }
                                    on:click=move |_| active_tab.set(id)
                                >
                                    <span>{icon}</span>
                                    <span>{label}</span>
                                </button>
                            }
                        })
                        .collect_view()}
                </aside>

                // Active Tab View
                <main class="main-col">
                    {move || match active_tab.get() {
                        "ai" => view! {
                            <AiScannerTab
                                app_state=app_state
                                active_tab=active_tab
                                toast_msg=toast_msg
                                trigger_cloud_sync=trigger_cloud_sync
                            />
                        }.into_view(),
                        "catalog" => view! {
                            <ThaiCatalogTab
                                app_state=app_state
                                active_tab=active_tab
                                toast_msg=toast_msg
                                trigger_cloud_sync=trigger_cloud_sync
                                delete_cloud_favorite=delete_cloud_favorite
                            />
                        }.into_view(),
                        "progress" => view! {
                            <ProgressTab
                                app_state=app_state
                                toast_msg=toast_msg
                                trigger_cloud_sync=trigger_cloud_sync
                            />
                        }.into_view(),
                        "plan" => view! {
                            <PlanAndAccountTab
                                app_state=app_state
                                auth_session=auth_session
                                supabase_cfg=supabase_cfg
                                active_tab=active_tab
                                toast_msg=toast_msg
                                trigger_cloud_sync=trigger_cloud_sync
                                is_syncing=is_syncing
                            />
                        }.into_view(),
                        _ => view! {
                            <DashboardTab
                                app_state=app_state
                                active_tab=active_tab
                                toast_msg=toast_msg
                                trigger_cloud_sync=trigger_cloud_sync
                                delete_cloud_meal=delete_cloud_meal
                                now_tick_ms=now_tick_ms
                            />
                        }.into_view(),
                    }}
                </main>
            </div>

            // Mobile Bottom Navigation
            <nav class="bottom-nav">
                {[
                    ("dashboard", "🌿", "วันนี้"),
                    ("ai", "📸", "สแกน AI"),
                    ("catalog", "🍲", "อาหารไทย"),
                    ("progress", "📈", "แนวโน้ม"),
                    ("plan", "☁️", "แผน & บัญชี"),
                ]
                .into_iter()
                .map(|(id, icon, short_lbl)| {
                    view! {
                        <button
                            class=move || if active_tab.get() == id { "bottom-tab active" } else { "bottom-tab" }
                            on:click=move |_| active_tab.set(id)
                        >
                            <span class="bottom-tab-icon">{icon}</span>
                            <span>{short_lbl}</span>
                        </button>
                    }
                })
                .collect_view()}
            </nav>
        </div>
    }
}
