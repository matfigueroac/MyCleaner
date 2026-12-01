#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use clap::{Parser, Subcommand};
use mycleaner::api;
use mycleaner::engine::{cleaner, health_check};
use mycleaner::state::AppState;
use std::ffi::c_void;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::WindowBuilderExtWindows;
use tao::window::{Icon, Theme, WindowBuilder};
use wry::{WebContext, WebViewBuilder};

const WINDOW_ICON_RGBA: &[u8] = include_bytes!("../assets/icon-32.rgba");

struct SingleInstanceGuard(*mut c_void);

impl SingleInstanceGuard {
    fn acquire() -> Option<Self> {
        use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
        use windows_sys::Win32::System::Threading::CreateMutexW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
        };
        let mutex_name: Vec<u16> = "Local\\MyCleaner_SingleInstance_v1"
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, mutex_name.as_ptr()) };
        if handle.is_null() {
            return Some(Self(std::ptr::null_mut()));
        }
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe { CloseHandle(handle) };
            let title: Vec<u16> = "MyCleaner".encode_utf16().chain(Some(0)).collect();
            let existing = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
            if !existing.is_null() {
                unsafe {
                    ShowWindow(existing, SW_RESTORE);
                    SetForegroundWindow(existing);
                }
            }
            return None;
        }
        Some(Self(handle))
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            use windows_sys::Win32::Foundation::CloseHandle;
            unsafe { CloseHandle(self.0) };
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum UserEvent {
    Theme(Theme),
    DragWindow,
    Minimize,
    ToggleMaximize,
    Close,
    SyncWindowState,
}

fn theme_bg_rgba(theme: Theme) -> (u8, u8, u8, u8) {
    match theme {
        Theme::Dark => (34, 37, 32, 255),
        _ => (248, 246, 241, 255),
    }
}

#[derive(Parser)]
#[command(name = "mycleaner", version, about = "MyCleaner para Windows")]
struct GuiCli {
    #[command(subcommand)]
    command: Option<GuiCommands>,
}

#[derive(Subcommand)]
enum GuiCommands {
    /// Run silent scheduled cleaning without opening the GUI window
    Clean {
        #[arg(long, default_value = "health-check", value_parser = ["health-check", "custom-clean"])]
        mode: String,
        #[arg(long)]
        quiet: bool,
    },
}

fn webview_data_dir() -> PathBuf {
    let base = dirs::data_local_dir()
        .or_else(dirs::config_dir)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("MyCleaner").join("WebView2");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn run_native_window(state: AppState) -> Result<(), Box<dyn std::error::Error>> {
    let Some(_instance_guard) = SingleInstanceGuard::acquire() else {
        return Ok(());
    };

    let listener = std::net::TcpListener::bind(("127.0.0.1", 0))?;
    listener.set_nonblocking(true)?;
    let addr = listener.local_addr()?;
    let url = format!("http://{addr}");
    let mut random = [0u8; 32];
    use windows_sys::Win32::Security::Cryptography::{
        BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
    };
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            random.as_mut_ptr(),
            random.len() as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status != 0 {
        return Err(io::Error::other("No se pudo iniciar la sesión local de Windows").into());
    }
    let session = blake3::Hash::from_bytes(random).to_hex().to_string();
    let init = format!(
        "if (self === top && location.origin === '{url}') {{ \
            Object.defineProperty(window, 'myCleanerSession', {{ value: '{session}' }}); \
            Object.defineProperty(window, 'myCleanerNativeChrome', {{ value: true }}); \
        }}"
    );
    let initial_theme = state
        .try_snapshot()
        .ok()
        .map(|s| {
            if s.theme == "dark" {
                Theme::Dark
            } else {
                Theme::Light
            }
        })
        .unwrap_or(Theme::Light);

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let shutdown_proxy = event_loop.create_proxy();

    let rt = tokio::runtime::Runtime::new()?;
    let app = api::build_router_with_shutdown(
        state,
        addr,
        session,
        Arc::new(move || {
            let _ = shutdown_proxy.send_event(UserEvent::Close);
        }),
    );

    std::thread::spawn(move || {
        rt.block_on(async move {
            let listener = tokio::net::TcpListener::from_std(listener).expect("loopback listener");
            let _ = axum::serve(listener, app).await;
        });
    });

    let window_icon = Icon::from_rgba(WINDOW_ICON_RGBA.to_vec(), 32, 32).ok();

    let window = WindowBuilder::new()
        .with_title("MyCleaner")
        .with_window_icon(window_icon)
        .with_theme(Some(initial_theme))
        .with_decorations(false)
        .with_undecorated_shadow(true)
        .with_inner_size(LogicalSize::new(1280.0, 820.0))
        .with_min_inner_size(LogicalSize::new(780.0, 530.0))
        .build(&event_loop)?;

    let mut web_context = WebContext::new(Some(webview_data_dir()));
    let page = format!("{url}/");
    let webview = WebViewBuilder::with_web_context(&mut web_context)
        .with_background_color(theme_bg_rgba(initial_theme))
        .with_initialization_script(&init)
        .with_navigation_handler(move |target| target.split('#').next() == Some(page.as_str()))
        .with_new_window_req_handler(|_| false)
        .with_ipc_handler(move |req| match req.body().as_str() {
            "theme:dark" => {
                let _ = proxy.send_event(UserEvent::Theme(Theme::Dark));
            }
            "theme:light" => {
                let _ = proxy.send_event(UserEvent::Theme(Theme::Light));
            }
            "window:drag" => {
                let _ = proxy.send_event(UserEvent::DragWindow);
            }
            "window:minimize" => {
                let _ = proxy.send_event(UserEvent::Minimize);
            }
            "window:toggle-maximize" => {
                let _ = proxy.send_event(UserEvent::ToggleMaximize);
            }
            "window:close" => {
                let _ = proxy.send_event(UserEvent::Close);
            }
            "window:sync" => {
                let _ = proxy.send_event(UserEvent::SyncWindowState);
            }
            _ => {}
        })
        .with_url(url)
        .build(&window)
        .map_err(|err| {
            io::Error::other(format!(
                "No se pudo iniciar la interfaz WebView2 de Windows.\n\
                 Asegúrate de tener instalado «Microsoft Edge WebView2 Runtime».\n\
                 Descarga oficial: https://developer.microsoft.com/microsoft-edge/webview2/\n\nDetalle técnico: {err}"
            ))
        })?;

    let mut last_maximized = window.is_maximized();
    let sync_maximized = |webview: &wry::WebView, is_max: bool| {
        let script = if is_max {
            "window.__setWindowMaximized && window.__setWindowMaximized(true);"
        } else {
            "window.__setWindowMaximized && window.__setWindowMaximized(false);"
        };
        let _ = webview.evaluate_script(script);
    };

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Theme(theme)) => {
                window.set_theme(Some(theme));
                let _ = webview.set_background_color(theme_bg_rgba(theme));
            }
            Event::UserEvent(UserEvent::DragWindow) => {
                let _ = window.drag_window();
            }
            Event::UserEvent(UserEvent::Minimize) => {
                window.set_minimized(true);
            }
            Event::UserEvent(UserEvent::ToggleMaximize) => {
                let next = !window.is_maximized();
                window.set_maximized(next);
                last_maximized = next;
                sync_maximized(&webview, next);
            }
            Event::UserEvent(UserEvent::Close) => {
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(UserEvent::SyncWindowState) => {
                last_maximized = window.is_maximized();
                sync_maximized(&webview, last_maximized);
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                let is_max = window.is_maximized();
                if is_max != last_maximized {
                    last_maximized = is_max;
                    sync_maximized(&webview, is_max);
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Focused(focused),
                ..
            } => {
                let script = if focused {
                    "window.__setWindowFocused && window.__setWindowFocused(true);"
                } else {
                    "window.__setWindowFocused && window.__setWindowFocused(false);"
                };
                let _ = webview.evaluate_script(script);
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

fn run(command: Option<GuiCommands>) -> Result<(), Box<dyn std::error::Error>> {
    let (state, recovered) = AppState::try_load_or_recover()?;
    if recovered {
        eprintln!(
            "Aviso: el archivo state.json estaba dañado; se respaldó y se restauró la configuración predeterminada."
        );
    }
    match command {
        Some(GuiCommands::Clean { mode, quiet: _ }) => {
            let exclusions = state.try_snapshot()?.exclusions;
            if mode == "health-check" {
                let res = health_check::fix_health_check(&exclusions);
                state.record_clean(
                    "health-check",
                    res.bytes_freed,
                    res.files_deleted,
                    res.elapsed_ms,
                )?;
            } else {
                let ids = cleaner::default_rule_ids();
                let res = cleaner::clean_rules(ids, &exclusions);
                state.record_clean(
                    "custom-clean",
                    res.bytes_freed,
                    res.files_deleted,
                    res.elapsed_ms,
                )?;
            }
        }
        None => return run_native_window(state),
    }
    Ok(())
}

fn main() {
    let cli = GuiCli::parse();
    let interactive = cli.command.is_none();
    if let Err(error) = run(cli.command) {
        let message = format!("MyCleaner no pudo completar la operación.\n\n{error}");
        eprintln!("{message}");
        if interactive {
            use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
            let message: Vec<_> = message.encode_utf16().chain(Some(0)).collect();
            let title: Vec<_> = "MyCleaner".encode_utf16().chain(Some(0)).collect();
            unsafe {
                MessageBoxW(
                    std::ptr::null_mut(),
                    message.as_ptr(),
                    title.as_ptr(),
                    MB_ICONERROR,
                );
            }
        }
        std::process::exit(1);
    }
}
