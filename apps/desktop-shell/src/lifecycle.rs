use std::{
    error::Error,
    path::{Path, PathBuf},
    sync::Arc,
};

use tauri::{
    App, AppHandle, DragDropEvent, Manager, Runtime, Theme, WebviewWindow, WebviewWindowBuilder,
    Window, WindowEvent, Wry,
    plugin::TauriPlugin,
    utils::{WindowEffect, config::WindowEffectsConfig},
    webview::NewWindowResponse,
    window::Color,
};
use tauri_plugin_window_state::StateFlags;
use velora_app_core::{AppConfig, Application};
use velora_platform::SystemCredentialStore;
use velora_protocol_core::Tls;
use velora_settings::{AppSettings, ThemePreference};

use crate::{
    commands::system_commands,
    error::startup_message,
    events::{event_bus, event_payloads::CoreNews, notifications},
    message_frame,
    state::AppState,
    tray,
};

pub const MAIN_WINDOW: &str = "main";
/// Passed when the system starts VELORA after signing in.
pub const HIDDEN: &str = "--hidden";
/// Runs VELORA against a separate profile directory. Used by the desktop tests.
const DATA_DIR_ENV: &str = "VELORA_DATA_DIR";

// Match `--desk` in apps/desktop/src/styles/tokens.css, so the window never flashes white.
const LIGHT_BACKGROUND: Color = Color(0xe5, 0xe9, 0xf0, 0xff);
const DARK_BACKGROUND: Color = Color(0x0f, 0x13, 0x1a, 0xff);

/// Whether the window shows the system's material (Mica) through its background. Decided once.
fn material() -> bool {
    static MATERIAL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *MATERIAL.get_or_init(velora_platform::has_window_material)
}

/// Tells the page before its first script, so the start screen and the styles can count on it.
#[cfg(windows)]
const MATERIAL_SCRIPT: &str = "window.__veloraMaterial = true;";

pub fn data_dir_override() -> Option<PathBuf> {
    std::env::var_os(DATA_DIR_ENV).filter(|value| !value.is_empty()).map(PathBuf::from)
}

pub fn window_state_plugin() -> TauriPlugin<Wry> {
    let flags = StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED;
    tauri_plugin_window_state::Builder::default().with_state_flags(flags).build()
}

#[cfg(not(feature = "test-support"))]
fn tls() -> Result<Tls, Box<dyn Error>> {
    Ok(Tls::new()?)
}

/// Certificates are still verified. Only the authority of the test servers is trusted as well.
#[cfg(feature = "test-support")]
fn tls() -> Result<Tls, Box<dyn Error>> {
    use rustls::pki_types::{CertificateDer, pem::PemObject};
    let path = std::env::var_os("VELORA_TEST_ROOT").ok_or("VELORA_TEST_ROOT is not set")?;
    Ok(Tls::with_extra_roots(vec![CertificateDer::from_pem_file(path)?])?)
}

async fn start_core(
    data_dir: &Path,
    service: String,
) -> (Result<Application, String>, AppSettings) {
    let tls = tls().map_err(|error| {
        tracing::error!(%error, "could not prepare secure connections");
        "Secure connections could not be prepared on this computer. The log file has the details."
            .to_owned()
    });
    let tls = match tls {
        Ok(tls) => tls,
        Err(message) => return (Err(message), AppSettings::default()),
    };
    let credentials = Arc::new(SystemCredentialStore::new(&service));
    match Application::start(AppConfig { data_dir: data_dir.to_owned(), credentials, tls }).await {
        Ok(application) => {
            let settings = application.settings().get().await.unwrap_or_default();
            (Ok(application), settings)
        }
        Err(error) => {
            tracing::error!(error = &error as &dyn Error, "application core failed to start");
            (Err(startup_message(&error)), AppSettings::default())
        }
    }
}

/// Starts logging and the application core, then opens the window. State is registered before the
/// window exists, so no command can arrive too early.
pub fn start(app: &mut App, data_dir: Option<PathBuf>) -> Result<(), Box<dyn Error>> {
    let webview_dir = data_dir.as_ref().map(|dir| dir.join("webview"));
    // A separate profile must not see the passwords of the normal one.
    let mut service = app.config().identifier.clone();
    let data_dir = match data_dir {
        Some(dir) => {
            service = format!("{service} ({})", dir.display());
            dir
        }
        None => app.path().app_local_data_dir()?,
    };

    let log = velora_observability::init(&data_dir.join("logs"), cfg!(debug_assertions));
    let log_error = log.as_ref().err().map(ToString::to_string);
    if let Some(error) = log_error {
        // Logging is not worth refusing to start over, and stderr is all that is left.
        #[allow(clippy::print_stderr)]
        {
            eprintln!("VELORA: file logging is off: {error}");
        }
    }
    tracing::info!(version = %app.package_info().version, "starting");

    let (application, settings) = tauri::async_runtime::block_on(start_core(&data_dir, service));
    let mail = application.as_ref().ok().map(|application| application.mail().clone());
    let state = AppState::new(application, log.ok());
    state.apply(&settings);
    app.manage(state);
    #[cfg(not(windows))]
    notifications::listen(app.handle());
    if let Err(error) = tray::create(app) {
        tracing::warn!(%error, "there is no tray icon");
    }
    tray::update(app.handle());
    if let Some(mail) = mail {
        tauri::async_runtime::spawn(event_bus::forward(app.handle().clone(), mail));
    }
    let hidden = settings.keep_running && std::env::args().any(|argument| argument == HIDDEN);
    open_main_window(app, settings.theme, webview_dir, hidden)
}

pub fn stop(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else { return };
    notifications::clear(app);
    if let Ok(application) = state.startup() {
        tauri::async_runtime::block_on(application.shutdown());
    }
    state.close_log();
}

pub fn window_event(window: &Window, event: &WindowEvent) {
    let Some(state) = window.try_state::<AppState>() else { return };
    match event {
        WindowEvent::CloseRequested { api, .. }
            if state.settings().keep_running && tray::exists(window.app_handle()) =>
        {
            api.prevent_close();
            let _ = window.hide();
            if let Some(window) = window.app_handle().get_webview_window(MAIN_WINDOW) {
                rest(&window, true);
            }
        }
        // Minimising, restoring and coming back from the tray.
        WindowEvent::Resized(_) | WindowEvent::Focused(true) => {
            if let Some(window) = window.app_handle().get_webview_window(MAIN_WINDOW) {
                let away =
                    window.is_minimized().unwrap_or(false) || !window.is_visible().unwrap_or(true);
                rest(&window, away);
            }
        }
        WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) if !paths.is_empty() => {
            let count = u32::try_from(paths.len()).unwrap_or(u32::MAX);
            state.set_dropped(paths.clone());
            event_bus::news(window.app_handle(), CoreNews::FilesDropped { count });
        }
        _ => {}
    }
}

pub fn focus_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        rest(&window, false);
    }
}

/// Lets the webview give back memory while nobody can see it, and asks for it again when the window
/// is back. Mail keeps arriving and is announced either way: that happens outside the webview.
// The WebView2 bindings mark every call as unsafe. This is the only place VELORA makes one.
#[cfg(windows)]
#[allow(unsafe_code)]
fn rest<R: Runtime>(window: &WebviewWindow<R>, away: bool) {
    use std::sync::atomic::{AtomicBool, Ordering};
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        ICoreWebView2_19,
    };
    use windows::core::Interface;

    static AWAY: AtomicBool = AtomicBool::new(false);
    if AWAY.swap(away, Ordering::Relaxed) == away {
        return;
    }
    let level = if away {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
    } else {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
    };
    let result = window.with_webview(move |webview| {
        // SAFETY: WebView2 is called on the thread that owns it, which `with_webview` runs on.
        let set = unsafe {
            webview
                .controller()
                .CoreWebView2()
                .and_then(|core| core.cast::<ICoreWebView2_19>())
                .and_then(|core| core.SetMemoryUsageTargetLevel(level))
        };
        // Older WebView2 runtimes do not know the level; they keep using memory as before.
        if let Err(error) = set {
            tracing::debug!(%error, "the webview kept its memory level");
        }
    });
    if let Err(error) = result {
        tracing::debug!(%error, "the webview kept its memory level");
    }
}

#[cfg(not(windows))]
fn rest<R: Runtime>(_window: &WebviewWindow<R>, _away: bool) {}

pub fn is_focused(app: &AppHandle) -> bool {
    let window = app.get_webview_window(MAIN_WINDOW);
    window.is_some_and(|window| window.is_focused().unwrap_or(false))
}

/// Applies the theme to the native window, which also drives `prefers-color-scheme` in the page.
pub fn apply_theme<R: Runtime>(app: &AppHandle<R>, theme: ThemePreference) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW)
        && let Err(error) = window.set_theme(native_theme(theme)).and_then(|()| paint(&window))
    {
        tracing::warn!(%error, "could not apply the window theme");
    }
}

fn native_theme(theme: ThemePreference) -> Option<Theme> {
    match theme {
        ThemePreference::System => None,
        ThemePreference::Light => Some(Theme::Light),
        ThemePreference::Dark => Some(Theme::Dark),
    }
}

fn paint<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    let dark = matches!(window.theme()?, Theme::Dark);
    if material() {
        // The material follows the theme of VELORA, which can differ from the system's.
        let effect = if dark { WindowEffect::MicaDark } else { WindowEffect::MicaLight };
        window.set_effects(WindowEffectsConfig { effects: vec![effect], ..Default::default() })?;
        return window.set_background_color(Some(Color(0, 0, 0, 0)));
    }
    window.set_background_color(Some(if dark { DARK_BACKGROUND } else { LIGHT_BACKGROUND }))
}

fn open_main_window(
    app: &App,
    theme: ThemePreference,
    webview_dir: Option<PathBuf>,
    hidden: bool,
) -> Result<(), Box<dyn Error>> {
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == MAIN_WINDOW)
        .ok_or("the main window is missing from tauri.conf.json")?;
    let dev_url = app.config().build.dev_url.clone();
    let handle = app.handle().clone();

    let mut builder = WebviewWindowBuilder::from_config(app.handle(), config)?
        .decorations(!cfg!(windows))
        .theme(native_theme(theme))
        // This webview can call commands, so it must only ever show VELORA's own pages. Some
        // platforms also ask here about the message frame, which runs no scripts.
        .on_navigation(move |url| {
            url.scheme() == "tauri"
                || url.host_str() == Some("tauri.localhost")
                || message_frame::is_frame(url)
                || (cfg!(debug_assertions)
                    && dev_url.as_ref().is_some_and(|dev| dev.origin() == url.origin()))
        })
        // Links in messages ask for a new window and get the system's browser instead.
        .on_new_window(move |url, _| {
            system_commands::follow_link(&handle, url);
            NewWindowResponse::Deny
        });
    // WebView2 keeps a spare page process ready for pages that VELORA never opens. Tauri's own
    // choices are kept: they turn off Edge's extra windows and its download check.
    #[cfg(windows)]
    {
        let args = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,SpareRendererForSitePerProcess";
        // Elevated CI runners ignore WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS. Only the isolated
        // desktop test may request a debugging port, which WebView2 chooses itself.
        #[cfg(feature = "test-support")]
        let args: &str =
            if webview_dir.is_some() && std::env::var("VELORA_TEST_CDP").as_deref() == Ok("1") {
                &format!("{args} --remote-debugging-port=0")
            } else {
                args
            };
        builder = builder.additional_browser_args(args);
    }
    if let Some(dir) = webview_dir {
        builder = builder.data_directory(dir);
    }
    #[cfg(windows)]
    if material() {
        builder = builder.transparent(true).initialization_script(MATERIAL_SCRIPT);
    }
    let window = builder.build()?;
    paint(&window)?;
    if hidden {
        rest(&window, true);
    } else {
        window.show()?;
    }
    Ok(())
}
