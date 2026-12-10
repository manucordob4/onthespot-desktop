// OnTheSpot para macOS: arranca el servidor Python interno (Contents/Resources/server)
// en 127.0.0.1:6768, muestra la interfaz cuando responde y lo detiene al salir.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, RunEvent, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

const PORT: u16 = 6768;

struct Server(Mutex<Option<Child>>);

/// Arranque o actualización en curso: el menú «Actualizar yt-dlp» no hace nada mientras tanto.
static BUSY: AtomicBool = AtomicBool::new(false);

fn server_dir(app: &AppHandle) -> PathBuf {
    app.path().resource_dir().expect("resource_dir").join("server")
}

fn data_dir(app: &AppHandle) -> PathBuf {
    app.path().app_data_dir().expect("app_data_dir")
}

/// El servidor con un entorno mínimo: nada de Homebrew, solo lo que va dentro de la app.
fn server_command(app: &AppHandle, args: &[&str]) -> Command {
    let srv = server_dir(app);
    let mut cmd = Command::new(srv.join("python/bin/python3"));
    cmd.args(["-I", "-B"]).arg(srv.join("entry.py")).args(args).env_clear();
    for key in ["HOME", "USER", "LOGNAME", "TMPDIR"] {
        if let Ok(v) = std::env::var(key) {
            cmd.env(key, v);
        }
    }
    cmd.env("LANG", "en_US.UTF-8")
        .env("PATH", format!("{}:/usr/bin:/bin:/usr/sbin:/sbin", srv.join("bin").display()))
        .env("FFMPEG_PATH", srv.join("bin/ffmpeg"))
        .env("ONTHESPOTDIR", data_dir(app))
        .env("ONTHESPOT_PORT", PORT.to_string())
        .env("ONTHESPOT_WEBUI_DIST", srv.join("ui"))
        .env("PROTOCOL_BUFFERS_PYTHON_IMPLEMENTATION", "python")
        .stdin(Stdio::null())
        // Grupo propio: al pararlo caen también ffmpeg y deno.
        .process_group(0);
    cmd
}

fn log_path(app: &AppHandle) -> PathBuf {
    data_dir(app).join("server.log")
}

fn start_server(app: &AppHandle) -> Result<(), String> {
    fs::create_dir_all(data_dir(app)).map_err(|e| e.to_string())?;
    if TcpListener::bind(("127.0.0.1", PORT)).is_err() {
        return Err(format!(
            "El puerto {PORT} está ocupado por otro programa. Ciérralo y vuelve a abrir OnTheSpot."
        ));
    }
    File::create(log_path(app)).map_err(|e| e.to_string())?;
    // En modo append: así las líneas que añade la app no se pisan con las del servidor.
    let log = OpenOptions::new().append(true).open(log_path(app)).map_err(|e| e.to_string())?;
    let child = server_command(app, &[])
        .stdout(log.try_clone().map_err(|e| e.to_string())?)
        .stderr(log)
        .spawn()
        .map_err(|e| format!("No se pudo arrancar el servidor: {e}"))?;
    let state = app.state::<Server>();
    *state.0.lock().unwrap() = Some(child);

    let addr: SocketAddr = ([127, 0, 0, 1], PORT).into();
    let deadline = Instant::now() + Duration::from_secs(120);
    while Instant::now() < deadline {
        if TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok() {
            wait_for_accounts(&addr);
            return Ok(());
        }
        if let Some(c) = state.0.lock().unwrap().as_mut() {
            if let Ok(Some(status)) = c.try_wait() {
                return Err(format!("El servidor se cerró al arrancar ({status}). Mira server.log."));
            }
        }
        thread::sleep(Duration::from_millis(250));
    }
    stop_server(app);
    Err("El servidor no respondió en 2 minutos. Mira server.log.".into())
}

/// La interfaz pide las cuentas una sola vez al cargar, y el servidor las inicia en segundo plano.
/// Esperamos a que estén todas, o a que el número deje de crecer 3 s (una cuenta que falla), máximo 20 s.
fn wait_for_accounts(addr: &SocketAddr) {
    let deadline = Instant::now() + Duration::from_secs(20);
    let (mut last, mut since) = (-1i64, Instant::now());
    while Instant::now() < deadline {
        if let Some(h) = http_get_json(addr, "/accounts/health") {
            let done = h["missing_services"].as_array().is_some_and(|m| m.is_empty());
            let n = h["authenticated_accounts"].as_i64().unwrap_or(0);
            if n != last {
                (last, since) = (n, Instant::now());
            }
            if done || (n > 0 && since.elapsed() >= Duration::from_secs(3)) {
                return;
            }
        }
        thread::sleep(Duration::from_millis(300));
    }
}

fn http_get_json(addr: &SocketAddr, path: &str) -> Option<serde_json::Value> {
    let mut s = TcpStream::connect_timeout(addr, Duration::from_millis(500)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    s.write_all(format!("GET {path} HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n").as_bytes()).ok()?;
    let mut resp = String::new();
    s.read_to_string(&mut resp).ok()?;
    serde_json::from_str(resp.split_once("\r\n\r\n")?.1).ok()
}

fn stop_server(app: &AppHandle) {
    let Some(mut child) = app.state::<Server>().0.lock().unwrap().take() else { return };
    let pgid = child.id() as libc::pid_t;
    unsafe { libc::killpg(pgid, libc::SIGTERM) };
    let deadline = Instant::now() + Duration::from_secs(6);
    while Instant::now() < deadline {
        if let Ok(Some(_)) = child.try_wait() {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    // También mata a los hijos que queden (ffmpeg, deno) aunque Python ya haya salido.
    unsafe { libc::killpg(pgid, libc::SIGKILL) };
    let _ = child.wait();
}

fn show_loading(app: &AppHandle, msg: &str) {
    if let Some(w) = app.get_webview_window("main") {
        let mut url = Url::parse("tauri://localhost/index.html").unwrap();
        url.query_pairs_mut().append_pair("msg", msg);
        let _ = w.navigate(url);
    }
}

fn show_ui(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.navigate(Url::parse(&format!("http://127.0.0.1:{PORT}/")).unwrap());
    }
}

fn dialog(app: &AppHandle, kind: MessageDialogKind, msg: &str) -> tauri_plugin_dialog::MessageDialogBuilder<tauri::Wry> {
    let d = app.dialog().message(msg).title("OnTheSpot").kind(kind);
    // Pegado a la ventana (hoja): sin ventana padre, el aviso no aparecía con la interfaz cargada.
    match app.get_webview_window("main") {
        Some(w) => d.parent(&w),
        None => d,
    }
}

fn alert(app: &AppHandle, kind: MessageDialogKind, msg: &str) {
    dialog(app, kind, msg).blocking_show();
}

/// Reiniciar el servidor corta las descargas en curso: si hay alguna, pregunta antes.
fn confirm_restart(app: &AppHandle, action: &str) -> bool {
    let addr: SocketAddr = ([127, 0, 0, 1], PORT).into();
    let active = http_get_json(&addr, "/queue/downloads/state")
        .and_then(|v| v["active"].as_i64())
        .unwrap_or(0);
    active == 0
        || dialog(
            app,
            MessageDialogKind::Warning,
            &format!("Hay {active} descarga(s) en curso. {action} reinicia el servidor y las corta; luego puedes reintentarlas desde la cola."),
        )
        .buttons(MessageDialogButtons::OkCancelCustom(action.into(), "Cancelar".into()))
        .blocking_show()
}

/// Versión de yt-dlp que el servidor cargó (la escribe entry.py al arrancar).
fn loaded_ytdlp(app: &AppHandle) -> String {
    fs::read_to_string(log_path(app))
        .ok()
        .and_then(|l| l.lines().find(|x| x.starts_with("yt-dlp ")).map(|x| x.split(" desde ").next().unwrap_or(x).to_string()))
        .unwrap_or_default()
}

fn boot(app: AppHandle) {
    BUSY.store(true, Ordering::SeqCst);
    thread::spawn(move || match start_server(&app) {
        Ok(()) => {
            show_ui(&app);
            BUSY.store(false, Ordering::SeqCst);
        }
        Err(e) => {
            alert(&app, MessageDialogKind::Error, &e);
            app.exit(1);
        }
    });
}

fn update_ytdlp(app: AppHandle) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    thread::spawn(move || {
        if !confirm_restart(&app, "Actualizar yt-dlp") {
            BUSY.store(false, Ordering::SeqCst);
            return;
        }
        show_loading(&app, "Actualizando yt-dlp…");
        stop_server(&app);
        let out = server_command(&app, &["--update-ytdlp"]).output();
        let mut summary = String::new();
        match &out {
            Ok(o) if o.status.success() => {
                for line in String::from_utf8_lossy(&o.stdout).lines() {
                    if line.starts_with("Antes:") || line.starts_with("Después:") || line.starts_with("La app") {
                        summary.push_str(line);
                        summary.push('\n');
                    }
                }
            }
            Ok(_) => summary = "La actualización falló. Se sigue usando la versión anterior. Mira server.log.".into(),
            Err(e) => summary = format!("No se pudo ejecutar la actualización: {e}"),
        }
        show_loading(&app, "Reiniciando el servidor…");
        let updated = matches!(&out, Ok(o) if o.status.success());
        let mut started = start_server(&app);
        if updated && started.is_err() && data_dir(&app).join("pylib").exists() {
            // Si el yt-dlp nuevo impide arrancar, volvemos al que lleva la app.
            let _ = fs::remove_dir_all(data_dir(&app).join("pylib"));
            summary.push_str("\nEl servidor no arrancó con la versión nueva; se vuelve a la incluida en la app.");
            started = start_server(&app);
        }
        // start_server vacía server.log: la salida de la actualización se añade después.
        if let Ok(mut log) = OpenOptions::new().create(true).append(true).open(log_path(&app)) {
            if let Ok(o) = &out {
                let _ = log.write_all(&o.stdout);
                let _ = log.write_all(&o.stderr);
            }
            let _ = writeln!(log, "[app] Resultado de Actualizar yt-dlp:\n{}", summary.trim());
        }
        finish_restart(&app, started, summary.trim());
    });
}

fn finish_restart(app: &AppHandle, started: Result<(), String>, summary: &str) {
    match started {
        Ok(()) => {
            show_ui(app);
            alert(app, MessageDialogKind::Info, summary);
            BUSY.store(false, Ordering::SeqCst);
        }
        Err(e) => {
            alert(app, MessageDialogKind::Error, &e);
            app.exit(1);
        }
    }
}

/// Borra pylib: el servidor vuelve a usar el yt-dlp que lleva la app.
fn revert_ytdlp(app: AppHandle) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    thread::spawn(move || {
        let pylib = data_dir(&app).join("pylib");
        if !pylib.exists() {
            alert(&app, MessageDialogKind::Info, &format!("Ya usas el yt-dlp incluido en la app ({}).", loaded_ytdlp(&app)));
            BUSY.store(false, Ordering::SeqCst);
            return;
        }
        if !confirm_restart(&app, "Volver al yt-dlp incluido") {
            BUSY.store(false, Ordering::SeqCst);
            return;
        }
        let before = loaded_ytdlp(&app);
        show_loading(&app, "Volviendo al yt-dlp incluido…");
        stop_server(&app);
        let _ = fs::remove_dir_all(&pylib);
        let started = start_server(&app);
        let summary = format!("Antes: {before}\nAhora: {} (incluido en la app)", loaded_ytdlp(&app));
        finish_restart(&app, started, &summary);
    });
}

fn open_downloads(app: &AppHandle) {
    let cfg = data_dir(app).join("otsconfig.json");
    let path = fs::read_to_string(cfg)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v["audio_download_path"].as_str().map(PathBuf::from))
        .unwrap_or_else(|| app.path().home_dir().unwrap().join("Music/OnTheSpot"));
    let _ = fs::create_dir_all(&path);
    let _ = Command::new("/usr/bin/open").arg(path).spawn();
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let sep = || PredefinedMenuItem::separator(app);
    let app_menu = Submenu::with_items(
        app,
        "OnTheSpot",
        true,
        &[
            &PredefinedMenuItem::about(app, Some("Acerca de OnTheSpot"), None)?,
            &sep()?,
            &MenuItem::with_id(app, "downloads", "Abrir carpeta de descargas", true, Some("CmdOrCtrl+Shift+D"))?,
            &MenuItem::with_id(app, "update", "Actualizar yt-dlp", true, None::<&str>)?,
            &MenuItem::with_id(app, "revert", "Volver al yt-dlp incluido", true, None::<&str>)?,
            &MenuItem::with_id(app, "log", "Ver registro (server.log)", true, Some("CmdOrCtrl+L"))?,
            &sep()?,
            &PredefinedMenuItem::hide(app, Some("Ocultar OnTheSpot"))?,
            &PredefinedMenuItem::hide_others(app, Some("Ocultar otros"))?,
            &sep()?,
            &PredefinedMenuItem::quit(app, Some("Salir de OnTheSpot"))?,
        ],
    )?;
    // Sin este menú no funcionan ⌘C / ⌘V en la ventana (por ejemplo, para pegar enlaces).
    let edit_menu = Submenu::with_items(
        app,
        "Edición",
        true,
        &[
            &PredefinedMenuItem::undo(app, Some("Deshacer"))?,
            &PredefinedMenuItem::redo(app, Some("Rehacer"))?,
            &sep()?,
            &PredefinedMenuItem::cut(app, Some("Cortar"))?,
            &PredefinedMenuItem::copy(app, Some("Copiar"))?,
            &PredefinedMenuItem::paste(app, Some("Pegar"))?,
            &PredefinedMenuItem::select_all(app, Some("Seleccionar todo"))?,
        ],
    )?;
    let window_menu = Submenu::with_items(
        app,
        "Ventana",
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some("Minimizar"))?,
            &PredefinedMenuItem::fullscreen(app, Some("Pantalla completa"))?,
            &PredefinedMenuItem::close_window(app, Some("Cerrar ventana"))?,
        ],
    )?;
    Menu::with_items(app, &[&app_menu, &edit_menu, &window_menu])
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Server(Mutex::new(None)))
        .menu(build_menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "downloads" => open_downloads(app),
            "update" => update_ytdlp(app.clone()),
            "revert" => revert_ytdlp(app.clone()),
            "log" => {
                let _ = Command::new("/usr/bin/open").args(["-a", "Console"]).arg(log_path(app)).spawn();
            }
            _ => {}
        })
        .setup(|app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("OnTheSpot")
                .inner_size(1280.0, 820.0)
                .min_inner_size(800.0, 560.0)
                // Enlaces con target="_blank" o window.open: al navegador del sistema.
                .on_new_window(|url, _| {
                    if matches!(url.scheme(), "http" | "https") {
                        let _ = Command::new("/usr/bin/open").arg(url.as_str()).spawn();
                    }
                    NewWindowResponse::Deny
                })
                .build()?;
            boot(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error al crear la app");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            stop_server(app);
        }
    });
}
