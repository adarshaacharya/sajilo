//! The Sajilo desktop shell.
//!
//! M4 is deliberately only a shell: a tray icon, a popover that opens and
//! dismisses, and nothing product-specific. The screens arrive in M6.

pub mod article_dates;
pub mod assistant;
pub mod background_refresh;
pub mod commands;
pub mod db;
pub mod feed;
pub mod notes;
pub mod prefs;
pub mod remote_config;
pub mod system;
pub mod tray;
pub mod typing_picks;
mod update_kind;
pub mod window;

use tauri::{Manager, WindowEvent};

/// Registers the updater plugin only when a real signing key was baked in at
/// build time (`SAJILO_UPDATER_PUBKEY`, set by `release-desktop.yml` once
/// `scripts/generate-updater-key.sh` has been run and the public half added to
/// CI secrets). Without it the plugin is left out entirely: a dev build or an
/// unsigned release has nothing to check with, and skipping registration is
/// how the Settings "check for updates" row knows to hide itself rather than
/// call a command that does not exist.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn register_updater(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    let Some(pubkey) = option_env!("SAJILO_UPDATER_PUBKEY") else {
        return builder;
    };
    // The pubkey itself isn't sensitive — it's also committed in
    // `tauri.conf.json`'s `plugins.updater.pubkey`, since the CLI needs its
    // own copy there to sign `latest.json` at build time. This env var is
    // what actually gates registration: its *absence* is what keeps the
    // updater plugin out of dev and unsigned builds entirely.
    builder.plugin(tauri_plugin_updater::Builder::new().pubkey(pubkey).build())
}

/// Whether this build was signed with a real updater key. The Settings screen
/// uses this to decide whether to show "check for updates" at all — calling
/// the updater plugin's JS API when it was never registered would just error.
#[tauri::command]
fn updater_enabled() -> bool {
    option_env!("SAJILO_UPDATER_PUBKEY").is_some()
}

/// Runs the GTK shell on X11 (XWayland) rather than as a native Wayland client.
///
/// Wayland deliberately denies a client any say over its own placement, and it
/// ignores GTK's skip-taskbar hint. For a tray popover both matter: without
/// them the window lands wherever the compositor likes — centred on GNOME,
/// nowhere near the tray icon it belongs to — and it picks up a dock entry that
/// `skipTaskbar: true` was supposed to prevent. Under XWayland the same binary
/// anchors itself beside the tray and sets `_NET_WM_STATE_SKIP_TASKBAR`, so the
/// popover behaves like the menu-bar utility it is on every desktop.
///
/// Respects an explicit `GDK_BACKEND` so anyone wanting the native Wayland
/// surface (and the centred, docked window that comes with it) can still ask.
/// And only asks for X11 where there is one: a Wayland session with XWayland
/// turned off (common on sway and Hyprland) has no `DISPLAY`, and forcing X11
/// there made GTK fail to start at all. Native Wayland places the popover
/// less well, but it opens.
/// Must run before GTK initialises, hence the top of [`run`].
#[cfg(target_os = "linux")]
fn prefer_x11_backend() {
    if std::env::var_os("GDK_BACKEND").is_some() || std::env::var_os("DISPLAY").is_none() {
        return;
    }
    // SAFETY: single-threaded — this is the first statement of `run`, which is
    // called straight from `main`, before Tauri or GTK spawns any thread.
    unsafe { std::env::set_var("GDK_BACKEND", "x11") };
}

/// Lets WebKitGTK play HLS (`.m3u8`) radio streams, which BBC Nepali uses.
///
/// Since WebKitGTK 2.38.4 native HLS playback is off unless this is set, so on
/// every Linux build that station failed while it played on macOS, where the
/// system player handles HLS itself. Respects an explicit value like
/// [`prefer_x11_backend`]. Must run before the webview starts.
#[cfg(target_os = "linux")]
fn enable_hls_playback() {
    const KEY: &str = "WEBKIT_GST_ENABLE_HLS_SUPPORT";
    if std::env::var_os(KEY).is_some() {
        return;
    }
    // SAFETY: as in `prefer_x11_backend` — still before any thread exists.
    unsafe { std::env::set_var(KEY, "1") };
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
#[allow(clippy::too_many_lines)]
pub fn run() {
    #[cfg(target_os = "linux")]
    {
        prefer_x11_backend();
        enable_hls_playback();
    }

    let mut builder = tauri::Builder::default();

    // One Sajilo at a time, registered first so a second launch exits before
    // it builds anything. Opening Sajilo again from the app menu used to start
    // a second, hidden copy, which looked like nothing happening; now it
    // brings up the window of the one already running.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            let has = |flag: &str| args.iter().any(|arg| arg == flag);
            if has(system::autostart::LOGIN_FLAG) {
                return;
            }
            if has(system::autostart::QUICK_NOTE_FLAG) {
                commands::note_windows::toggle_quick_note(app);
            } else if has(system::autostart::ASK_FLAG) && assistant::engine().is_some() {
                commands::assistant::shortcut_pressed(app);
            } else if has(system::autostart::ASK_TYPING_FLAG) && assistant::engine().is_some() {
                commands::assistant::assistant_open(app.clone(), None);
            } else if has(system::autostart::TOGGLE_FLAG) {
                window::toggle(app);
            } else if let Some(main) = window::main_window(app) {
                window::show(&main);
            }
        }));
    }

    builder = builder
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_positioner::init())
        .plugin(tauri_plugin_process::init());

    // Autostart is desktop-only: a platform with no login items has nothing to
    // register.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        builder = builder.plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![system::autostart::LOGIN_FLAG]),
        ));
        builder = register_updater(builder);
        builder = builder.plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    commands::shortcuts::fired(app, shortcut, event.state);
                })
                .build(),
        );
    }

    let app = builder
        .setup(|app| {
            // Data saved by a newer Sajilo: say so and offer the download,
            // instead of failing to start. Nothing below runs, so the data is
            // left untouched for the newer app to open.
            if db::written_by_newer(app.handle()).is_some() {
                system::front::started();
                system::newer_data::explain_and_quit(app.handle());
                return Ok(());
            }
            // Create and migrate the single local database before any tray or
            // notification code reads user-owned state.
            db::open(app.handle()).map_err(std::io::Error::other)?;
            commands::error_report::watch_crashes(app.handle());
            commands::error_report::watch_freezes(app.handle());
            commands::error_report::watch_sources(app.handle());
            commands::keeper::move_medicine_to_plans(app.handle());
            // The last verified remote config, before any screen reads a
            // joke, a holiday or a source.
            remote_config::restore(app.handle());
            // Before anything can show the popover: a kept one opens where it
            // was left.
            window::load_kept(app.handle());
            commands::assistant::open_parts(app.handle());
            // Menu-bar utility by default: no Dock icon, no taskbar entry.
            app.manage(commands::bazar::BazarCache::default());
            app.manage(commands::stocks::StocksCache::default());
            app.manage(commands::ipos::IposCache::default());
            app.manage(commands::jobs::JobsCache::default());
            app.manage(commands::electricity::ElectricityCache::default());
            app.manage(commands::internet::InternetCache::default());
            app.manage(commands::boid::BoidCache::default());
            app.manage(commands::dividends::DividendsCache::default());
            app.manage(commands::mutual_funds::MutualFundsCache::default());
            app.manage(commands::crypto::CryptoCache::default());
            app.manage(commands::nepse_intraday::NepseIntradayCache::default());
            app.manage(commands::rashifal::RashifalCache::default());
            app.manage(commands::radio::RadioCache::default());
            app.manage(commands::weather::WeatherCache::default());
            app.manage(commands::forex::ForexCache::default());
            app.manage(commands::news::NewsCache::default());
            app.manage(remote_config::RemoteConfig::default());
            app.manage(commands::focus::FocusRuntime::default());
            app.manage(commands::reminder_card::ReminderQueue::default());
            system::dock::set_hidden(app.handle(), true);
            tray::build(app.handle())?;
            if system::card_probe::enabled() {
                system::card_probe::start(app.handle());
            }
            // Clear chrome + popover vibrancy so the web UI sits on frosted glass
            // (Swift Patro) and CSS border-radius isn't painted on a square plate.
            if let Some(main) = app.get_webview_window(window::MAIN) {
                let _ = main.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)));
                #[cfg(target_os = "macos")]
                window::polish_macos_chrome(&main);
                #[cfg(target_os = "windows")]
                window::fit_windows_shadow(&main);
                // Left pinned, or mini, last time: the same floating and size.
                window::apply_window_kind(&main);
            }
            if let Some(update) = app.get_webview_window(window::UPDATE) {
                let _ = update.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)));
                // GTK won't resize a fixed-size window, and the page fits it
                // to what it says; see `window::fit_update`.
                #[cfg(target_os = "linux")]
                let _ = update.set_resizable(true);
                #[cfg(target_os = "macos")]
                window::polish_macos_chrome(&update);
                #[cfg(target_os = "windows")]
                window::fit_windows_shadow(&update);
            }
            // Delivers anything missed while the app was closed, then sleeps
            // until the next reminder rather than polling.
            // Before the scheduler starts, so its first delivery already
            // knows: a new install gets a few quiet minutes for setup.
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            if system::autostart::is_first_run(app.handle()) {
                commands::notify::hold_for_first_run();
            }
            commands::notify::spawn_scheduler(app.handle().clone());
            background_refresh::spawn(app.handle().clone());
            commands::news_follow::spawn(app.handle().clone());
            commands::price_alerts::spawn(app.handle().clone());
            commands::focus::spawn(app.handle().clone());
            commands::rashifal::reminder::spawn(app.handle().clone());
            commands::link_watch::sync(app.handle());
            // Notes left on the desktop come back where they were, and the
            // shortcuts that work over any app start listening.
            commands::note_windows::restore_stickies(app.handle());
            commands::shortcuts::register_stored(app.handle());

            // Opened on purpose, Sajilo shows itself; started at login, it
            // waits in the tray. Before this, only the very first launch
            // showed the window, so on a desktop whose tray icon was missing
            // or unnoticed, every later launch appeared to do nothing.
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            {
                let first_run = system::autostart::apply_first_run_default(app.handle());
                if first_run {
                    // Existing installs recorded their first run long ago, so
                    // only a new one is offered the setup card.
                    let _ = db::set_json(
                        app.handle(),
                        prefs::SETUP_CARD_PENDING,
                        &serde_json::Value::Bool(true),
                    );
                }
                system::autostart::refresh_login_item(app.handle());
                // After a quiet restart into an update, it comes back the way
                // it was: in the tray, or pinned open.
                let quiet_restart =
                    system::update_restart::returning_from_quiet_restart(app.handle());
                let show = quiet_restart
                    .unwrap_or_else(|| first_run || !system::autostart::launched_at_login());
                system::front::started();
                if show && let Some(main) = window::main_window(app.handle()) {
                    window::show(&main);
                }
            }

            // Windows hides new tray icons behind the ^ arrow, so tell the user
            // where Sajilo went. Once per install; see `system::tray_pin`.
            #[cfg(target_os = "windows")]
            system::tray_pin::notify_once(app.handle());

            // Run from the disk image or a quarantined download, a Mac copy
            // can't replace itself, so no update would ever install. Once
            // per install it offers to move where it can.
            #[cfg(target_os = "macos")]
            system::move_to_applications::offer_once(app.handle());

            Ok(())
        })
        .on_window_event(|window, event| match event {
            // The popover is hidden, never closed — closing would destroy the
            // webview and with it every loaded feed and scroll position.
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                if window.label() == window::MAIN {
                    if let Some(main) = window.get_webview_window(window::MAIN) {
                        window::hide(&main);
                    }
                } else if window.label() == system::card_window::SAVE {
                    // Hidden, it would hold back every card after it.
                    commands::link_card::close(window.app_handle());
                } else {
                    let _ = window.hide();
                }
            }
            WindowEvent::Moved(_) if window.label() == window::MAIN => {
                if let Some(main) = window.get_webview_window(window::MAIN) {
                    window::remember_move(&main);
                }
            }
            WindowEvent::Moved(_) if window.label() == commands::assistant::ASSISTANT => {
                commands::assistant::window_moved(window);
            }
            WindowEvent::Resized(size) if window.label() == window::MAIN => {
                if let Some(main) = window.get_webview_window(window::MAIN) {
                    window::remember_resize(&main, *size);
                }
            }
            WindowEvent::Focused(focused)
                if window.label() == commands::note_windows::QUICK_NOTE =>
            {
                commands::note_windows::quick_note_focus(window, *focused);
            }
            WindowEvent::Focused(focused) if window.label() == commands::assistant::ASSISTANT => {
                commands::assistant::focus_changed(window, *focused);
            }
            WindowEvent::Focused(focused) if window.label() == window::MAIN => {
                if let Some(main) = window.get_webview_window(window::MAIN) {
                    window::hide_on_blur(&main, *focused);
                }
            }
            _ => {}
        })
        .invoke_handler(system::freeze::naming_commands(tauri::generate_handler![
            commands::bazar::get_bazar,
            commands::bazar::get_metal_history,
            commands::stocks::get_stock_chart,
            commands::stocks::get_stock_fundamentals,
            commands::stocks::get_stocks,
            commands::portfolio::stock_portfolio,
            commands::portfolio::estimate_stock_trade,
            commands::portfolio::save_stock_transaction,
            commands::portfolio::delete_stock_transaction,
            commands::ipos::get_ipos,
            commands::games::shabda_get,
            commands::games::shabda_letter,
            commands::games::shabda_next,
            commands::games::quiz_get,
            commands::games::quiz_start,
            commands::games::quiz_answer,
            commands::games::quiz_next,
            commands::games::quiz_quit,
            commands::games::quiz_daily,
            commands::games::quiz_daily_answer,
            commands::games::quiz_daily_enable,
            commands::games::shabda_hint,
            commands::games::kata_get,
            commands::games::kata_new,
            commands::games::kata_play,
            commands::games::rps_get,
            commands::games::rps_new,
            commands::games::rps_throw,
            commands::games::saap_get,
            commands::games::saap_new,
            commands::games::saap_roll,
            commands::games::chungi_get,
            commands::games::chungi_record,
            commands::games::jhandi_get,
            commands::games::jhandi_roll,
            commands::games::jhandi_refill,
            commands::games::jhandi_start_over,
            commands::games::sudoku_get,
            commands::games::sudoku_new,
            commands::games::sudoku_set,
            commands::games::bagh_get,
            commands::games::bagh_new,
            commands::games::bagh_play,
            commands::jobs::job_sources,
            commands::electricity::nea_offices,
            commands::electricity::get_nea_account,
            commands::electricity::set_nea_account,
            commands::electricity::clear_nea_account,
            commands::electricity::get_electricity,
            commands::internet::get_worldlink_accounts,
            commands::internet::add_worldlink_account,
            commands::internet::rename_worldlink_account,
            commands::internet::remove_worldlink_account,
            commands::internet::get_internet,
            commands::boid::get_boid_accounts,
            commands::boid::set_boid_accounts,
            commands::boid::get_boid_report,
            commands::jobs::get_jobs,
            commands::jobs::job_detail,
            commands::jobs::mark_jobs_seen,
            commands::jobs::remind_job_deadline,
            commands::jobs::forget_job_deadline,
            commands::dividends::get_dividends,
            commands::mutual_funds::get_mutual_funds,
            commands::mutual_funds::get_fund_nav_history,
            commands::crypto::get_crypto,
            commands::crypto::get_crypto_chart,
            commands::crypto::get_crypto_coins,
            commands::crypto::search_crypto,
            commands::crypto::crypto_current_ids,
            commands::sips::sip_statuses,
            commands::sips::set_sip,
            commands::sips::remove_sip,
            commands::sips::mark_sip_paid,
            commands::sips::remind_sip_tomorrow,
            commands::nepse_intraday::get_nepse_intraday,
            commands::rashifal::get_rashifal,
            commands::rashifal::get_rashifal_period,
            commands::rashifal::reminder::rashifal_read,
            commands::radio::get_stations,
            commands::radio::station_stream,
            commands::weather::get_weather,
            commands::weather::list_places,
            commands::forex::get_forex,
            commands::forex::get_forex_history,
            commands::news::get_news,
            commands::news::search_news,
            commands::notes::notes_list,
            commands::notes::notes_open,
            commands::notes::notes_save,
            commands::notes::notes_remember_cursor,
            commands::notes::notes_create,
            commands::notes::notes_move,
            commands::notes::notes_pin,
            commands::notes::notes_reorder_pinned,
            commands::notes::notes_trash,
            commands::notes::notes_restore,
            commands::notes::notes_trash_list,
            commands::notes::notes_delete_forever,
            commands::notes::notes_today,
            commands::notes::notes_today_label,
            commands::notes::notes_reminder_add,
            commands::notes::notes_reminder_remove,
            commands::notes::notes_export,
            commands::notes::notes_export_all,
            commands::notes::notes_image_add,
            commands::notes::notes_image_add_paths,
            commands::notes::notes_image,
            commands::notes::notes_jot,
            commands::notes::notes_search,
            commands::notes::notes_as_text,
            commands::notes::notes_remove_ticked,
            commands::notes::notes_tasks,
            commands::notes::notes_task_toggle,
            commands::notes::notes_due_words,
            commands::notes::notes_create_folder,
            commands::notes::notes_rename_folder,
            commands::notes::notes_delete_folder,
            commands::notes::notes_add_line,
            commands::links::links_list,
            commands::links::links_save,
            commands::links::links_edit,
            commands::links::links_save_copied,
            commands::link_card::link_card,
            commands::link_card::link_card_save,
            commands::link_card::link_card_words,
            commands::link_card::link_card_move,
            commands::link_card::link_card_new_folder,
            commands::link_card::link_card_remind,
            commands::link_card::link_card_undo,
            commands::link_card::link_card_put_back,
            commands::link_card::link_card_close,
            commands::link_watch::link_offer_enabled,
            commands::link_watch::set_link_offer_enabled,
            commands::note_windows::notes_open_window,
            commands::note_windows::notes_stick,
            commands::note_windows::notes_unstick,
            commands::note_windows::notes_sticky,
            commands::note_windows::notes_sticky_update,
            commands::note_windows::quick_note_hide,
            commands::note_windows::quick_note_open,
            commands::shortcuts::global_shortcut,
            commands::shortcuts::set_global_shortcut,
            commands::shortcuts::global_shortcuts_recording,
            commands::assistant::assistant_info,
            commands::assistant::assistant_open,
            commands::assistant::assistant_parts,
            commands::assistant::assistant_parts_get,
            commands::assistant::assistant_parts_pause,
            commands::assistant::assistant_parts_resume,
            commands::assistant::assistant_parts_cancel,
            commands::assistant::assistant_parts_remove,
            commands::assistant::assistant_update,
            commands::assistant::assistant_update_stop,
            commands::assistant::assistant_update_hide,
            commands::assistant::assistant_updates_itself,
            commands::assistant::assistant_english_letters,
            commands::assistant::assistant_in_english_letters,
            commands::assistant::assistant_voice,
            commands::assistant::assistant_decline,
            commands::assistant::assistant_met,
            commands::assistant::assistant_sound_settings,
            commands::assistant::assistant_listen,
            commands::assistant::assistant_say,
            commands::assistant::assistant_listen_end,
            commands::assistant::assistant_ask,
            commands::assistant::assistant_next,
            commands::assistant::assistant_confirm,
            commands::assistant::assistant_undo,
            commands::ask_sharing::assistant_used,
            commands::ask_sharing::assistant_shared_id,
            commands::assistant::assistant_hide,
            commands::assistant::assistant_fit,
            commands::assistant::assistant_glass,
            commands::assistant::assistant_drag,
            commands::assistant::assistant_keep,
            commands::news::news_sources,
            commands::tips::break_tip,
            commands::news_follow::news_follows,
            commands::news_follow::set_news_follow,
            commands::news_follow::set_news_daily_times,
            commands::news_follow::set_news_every_hours,
            commands::price_alerts::price_alerts,
            commands::price_alerts::set_price_alert,
            commands::price_alerts::delete_price_alert,
            commands::announcement::get_announcement,
            commands::announcement::dismiss_announcement,
            remote_config::remote_config_status,
            remote_config::check_remote_config,
            remote_config::config_directory,
            remote_config::config_offices,
            commands::calendar::today,
            commands::calendar::month_grid,
            commands::calendar::shift_month,
            commands::calendar::bs_to_ad,
            commands::calendar::ad_to_bs,
            commands::calendar::events_for,
            commands::calendar::upcoming_events,
            commands::calendar::find_festival,
            commands::calendar::festival_of,
            commands::calendar::world_places,
            commands::calendar::next_holiday,
            commands::calendar::supported_range,
            commands::calendar::panchanga_for,
            commands::plans::list_plans,
            commands::plans::plans_for_day,
            commands::plans::plan_days,
            commands::plans::upcoming_plans_list,
            commands::plans::save_plan,
            commands::plans::set_plan_done,
            commands::plans::quick_plan,
            commands::plans::delete_plan,
            commands::focus::focus_snapshot,
            commands::focus::focus_joke_decks,
            commands::focus::set_focus_settings,
            commands::focus::enable_recommended_breaks,
            commands::focus::disable_breaks,
            commands::focus::log_focus_water,
            commands::focus::pause_focus,
            commands::focus::finish_focus_break,
            commands::focus::preview_focus_break,
            commands::keeper::keeper_snapshot,
            commands::keeper::resolve_keeper_date,
            commands::keeper::save_keeper_person,
            commands::keeper::delete_keeper_person,
            commands::keeper::save_keeper_item,
            commands::keeper::delete_keeper_item,
            commands::keeper::save_keeper_record,
            commands::keeper::advance_keeper_record,
            commands::keeper::complete_keeper_item,
            commands::attachments::list_keeper_attachments,
            commands::attachments::summarize_keeper_attachments,
            commands::attachments::add_keeper_attachments_from_paths,
            commands::attachments::add_keeper_attachment_bytes,
            commands::attachments::get_keeper_attachment,
            commands::attachments::delete_keeper_attachment,
            commands::attachments::rotate_keeper_attachment,
            commands::attachments::export_keeper_attachment,
            commands::attachments::discard_keeper_attachments,
            commands::attachments::open_keeper_viewer,
            commands::keeper::delete_keeper_record,
            commands::storage::get_setting,
            commands::storage::set_setting,
            commands::storage::delete_setting,
            commands::external::open_external_url,
            commands::tools::convert_land,
            commands::tools::land_breakdown,
            commands::tools::convert_weight,
            commands::tools::compute_vat,
            commands::typing::typing_read,
            commands::typing::typing_choices,
            commands::typing::typing_remember,
            commands::typing::typing_remembered,
            commands::typing::typing_forget,
            commands::typing::notes_transliterate,
            commands::typing::convert_preeti,
            commands::typing::spell_name,
            commands::tools::compute_interest,
            commands::tools::group_number,
            commands::backup::export_backup,
            commands::backup::import_backup,
            commands::backup::is_first_run,
            commands::telemetry::record_usage,
            commands::error_report::report_error,
            commands::backup::mark_launched,
            commands::notify::notification_permission,
            commands::notify::request_notification_permission,
            commands::notify::pending_notifications,
            commands::reminder_card::current_reminder,
            commands::reminder_card::fit_card,
            commands::reminder_card::dismiss_reminder,
            commands::reminder_card::open_screen,
            commands::reminder_card::preview_reminder_card,
            commands::momo::momo_ask,
            commands::momo::momo_ask_answered,
            commands::notify::get_notification_options,
            commands::notify::set_notification_options,
            commands::notify::pause_reminders,
            system::autostart::is_autostart_enabled,
            system::autostart::set_autostart,
            system::autostart::set_dock_icon_visible,
            system::autostart::is_dock_icon_visible,
            commands::tray::refresh_tray,
            commands::tray::quit_app,
            commands::tray::gnome_button,
            commands::tray::set_gnome_button,
            commands::tray::hide_popover,
            commands::tray::popover_pointer,
            commands::tray::popover_kept,
            commands::tray::set_popover_kept,
            commands::tray::popover_pinned_on_top,
            commands::tray::set_popover_pinned_on_top,
            commands::tray::popover_mini_on_top,
            commands::tray::set_popover_mini_on_top,
            commands::tray::popover_mini,
            commands::tray::set_popover_mini,
            commands::tray::set_tray_update,
            commands::tray::pin_popover,
            updater_enabled,
            update_kind::update_install_kind,
            system::update_restart::update_installed,
            system::update_restart::fit_update_window,
            system::update_restart::update_downloaded,
            system::update_restart::set_audio_playing,
        ]))
        .build(context())
        .expect("error while building Sajilo");
    system::front::hold_while_starting();
    app.run(|app, event| {
        if matches!(event, tauri::RunEvent::Exit) {
            commands::link_card::quitting(app);
            commands::assistant::quitting();
            system::freeze::quitting();
        }
        // macOS never starts a second copy: opening Sajilo again from
        // Finder, Spotlight or Launchpad sends the running one a reopen
        // instead, which it answers the way the other platforms answer a
        // second launch (see the single-instance plugin above).
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = event
            && let Some(main) = window::main_window(app)
        {
            window::show(&main);
        }
    });
}

/// Identifier for debug builds. `tauri dev` however it is started — a launch
/// config, a terminal, an editor — then keeps its own database, settings,
/// login item and single-instance lock, and can never migrate the installed
/// Sajilo's data to a version that app cannot read.
const DEV_IDENTIFIER: &str = "com.sajilo.dev";

fn context() -> tauri::Context<tauri::Wry> {
    let mut context = tauri::generate_context!();
    if cfg!(debug_assertions) {
        let config = context.config_mut();
        DEV_IDENTIFIER.clone_into(&mut config.identifier);
        config.product_name = Some("Sajilo Dev".to_owned());
    }
    context
}
