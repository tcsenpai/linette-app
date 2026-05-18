mod config;
mod db;
mod telegram;

use chrono::{TimeZone, Utc};
use grammers_client::Update;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition};
use tauri_plugin_notification::NotificationExt;

use crate::config::{NotifMode, Preferences};
use crate::db::{Db, Direction, MediaKind, MediaRecord};
use crate::telegram::{
    classify_media, media_filename, media_mime, media_size, SendCodeOutcome, SignInOutcome,
    TgClient,
};

#[derive(Default)]
struct AppState {
    tg: Mutex<Option<Arc<TgClient>>>,
    db: Mutex<Option<Arc<Db>>>,
    chat_id: Mutex<Option<String>>,
    chat_peer_id: Mutex<Option<i64>>,
    prefs: Mutex<Preferences>,
    polling: Mutex<bool>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UiMessage {
    pub id: i64,
    pub direction: String,
    pub text: String,
    pub ts: String,
    pub read: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_mime: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_size: Option<i64>,
}

impl From<db::Message> for UiMessage {
    fn from(m: db::Message) -> Self {
        Self {
            id: m.id,
            direction: match m.direction {
                Direction::In => "in".into(),
                Direction::Out => "out".into(),
            },
            text: m.text,
            ts: m.ts.to_rfc3339(),
            read: m.read,
            media_kind: m.media_kind.map(|k| k.as_str().to_string()),
            media_path: m.media_path,
            media_name: m.media_name,
            media_mime: m.media_mime,
            media_size: m.media_size,
        }
    }
}

fn media_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = data_dir(app)?.join("media");
    std::fs::create_dir_all(&dir).ok();
    Ok(dir)
}

fn extension_for_mime(mime: &str) -> &str {
    match mime {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "video/mp4" => "mp4",
        "video/quicktime" => "mov",
        "audio/ogg" => "ogg",
        "audio/mpeg" => "mp3",
        "audio/mp4" => "m4a",
        "application/pdf" => "pdf",
        _ => "bin",
    }
}

#[derive(Debug, Serialize)]
pub struct ConfigStatus {
    pub configured: bool,
    pub signed_in: bool,
    pub has_chat: bool,
    pub notif_mode: String,
    pub dock_hidden: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum LoginStage {
    AlreadySignedIn,
    NeedsCode,
    NeedsPassword,
    SignedIn,
}

fn data_dir(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).ok();
    Ok(dir)
}

fn session_path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(data_dir(app)?.join("tg.session"))
}

fn db_path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(data_dir(app)?.join("linette.db"))
}

async fn ensure_tg(app: &tauri::AppHandle, state: &AppState) -> Result<Arc<TgClient>, String> {
    if let Some(tg) = state.tg.lock().clone() {
        return Ok(tg);
    }
    let path = session_path(app)?;
    let tg = TgClient::connect(path).await.map_err(|e| e.to_string())?;
    let tg = Arc::new(tg);
    *state.tg.lock() = Some(tg.clone());
    Ok(tg)
}

async fn ensure_db(app: &tauri::AppHandle, state: &AppState) -> Result<Arc<Db>, String> {
    if let Some(db) = state.db.lock().clone() {
        return Ok(db);
    }
    let dir = data_dir(app)?;
    let key = config::get_or_create_db_key(&dir).map_err(|e| e.to_string())?;
    let path = db_path(app)?;
    let db = Db::open(path, &key).map_err(|e| e.to_string())?;
    let db = Arc::new(db);
    *state.db.lock() = Some(db.clone());
    Ok(db)
}

#[tauri::command]
async fn resize_anchored(
    app: tauri::AppHandle,
    width: f64,
    height: f64,
    anchor_x: f64,
    anchor_y: f64,
) -> Result<(), String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "main window not found".to_string())?;

    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let monitor = window
        .current_monitor()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "no monitor".to_string())?;

    let mon_pos = monitor.position();
    let mon_size = monitor.size();
    let mon_left = mon_pos.x as f64 / scale;
    let mon_top = mon_pos.y as f64 / scale;
    let mon_right = mon_left + (mon_size.width as f64 / scale);
    let mon_bottom = mon_top + (mon_size.height as f64 / scale);

    let cur_size = window.outer_size().map_err(|e| e.to_string())?;
    let cur_pos = window.outer_position().map_err(|e| e.to_string())?;
    let start_w = cur_size.width as f64 / scale;
    let start_h = cur_size.height as f64 / scale;
    let start_x = cur_pos.x as f64 / scale;
    let start_y = cur_pos.y as f64 / scale;

    let mut target_x = (anchor_x - width).round();
    let mut target_y = (anchor_y - height).round();
    target_x = target_x.max(mon_left).min(mon_right - width);
    target_y = target_y.max(mon_top).min(mon_bottom - height);

    let steps: u32 = 14;
    let total_ms: u64 = 240;
    let step_ms = total_ms / steps as u64;

    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let eased = 1.0 - (1.0 - t).powi(3);
        let w = start_w + (width - start_w) * eased;
        let h = start_h + (height - start_h) * eased;
        let x = start_x + (target_x - start_x) * eased;
        let y = start_y + (target_y - start_y) * eased;
        window
            .set_size(LogicalSize::new(w, h))
            .map_err(|e| e.to_string())?;
        window
            .set_position(LogicalPosition::new(x, y))
            .map_err(|e| e.to_string())?;
        tokio::time::sleep(std::time::Duration::from_millis(step_ms)).await;
    }

    window
        .set_size(LogicalSize::new(width, height))
        .map_err(|e| e.to_string())?;
    window
        .set_position(LogicalPosition::new(target_x, target_y))
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn open_devtools(app: tauri::AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "main window not found".to_string())?;
    window.open_devtools();
    Ok(())
}

#[tauri::command]
async fn focus_window(app: tauri::AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "main window not found".to_string())?;
    window.set_focus().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn quit_app(app: tauri::AppHandle) -> Result<(), String> {
    app.exit(0);
    Ok(())
}

#[tauri::command]
async fn get_config_status(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<ConfigStatus, String> {
    let tg = ensure_tg(&app, &state).await?;
    let signed_in = tg.is_authorized().await.unwrap_or(false);
    let dir = data_dir(&app)?;
    let has_chat = config::get_chat_id(&dir).ok().flatten().is_some();
    let prefs = state.prefs.lock().clone();
    Ok(ConfigStatus {
        configured: signed_in && has_chat,
        signed_in,
        has_chat,
        notif_mode: match prefs.notif_mode {
            NotifMode::Off => "off",
            NotifMode::Pulse => "pulse",
            NotifMode::Notif => "notif",
            NotifMode::Both => "both",
        }
        .into(),
        dock_hidden: prefs.dock_hidden,
    })
}

#[tauri::command]
async fn login_send_code(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    phone: String,
) -> Result<LoginStage, String> {
    let tg = ensure_tg(&app, &state).await?;
    match tg.send_code(&phone).await.map_err(|e| e.to_string())? {
        SendCodeOutcome::AlreadyAuthed => Ok(LoginStage::AlreadySignedIn),
        SendCodeOutcome::NeedsCode => Ok(LoginStage::NeedsCode),
    }
}

#[tauri::command]
async fn login_submit_code(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    code: String,
) -> Result<LoginStage, String> {
    let tg = ensure_tg(&app, &state).await?;
    match tg.sign_in_with_code(&code).await.map_err(|e| e.to_string())? {
        SignInOutcome::Authorized => Ok(LoginStage::SignedIn),
        SignInOutcome::Needs2fa => Ok(LoginStage::NeedsPassword),
    }
}

#[tauri::command]
async fn login_submit_2fa(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    password: String,
) -> Result<LoginStage, String> {
    let tg = ensure_tg(&app, &state).await?;
    tg.submit_2fa(&password).await.map_err(|e| e.to_string())?;
    Ok(LoginStage::SignedIn)
}

#[tauri::command]
async fn set_hermes_chat(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    identifier: String,
) -> Result<String, String> {
    let tg = ensure_tg(&app, &state).await?;
    let chat = tg
        .resolve_chat(&identifier)
        .await
        .map_err(|e| e.to_string())?;
    let label = {
        let n = chat.name();
        if n.is_empty() { identifier.clone() } else { n.to_string() }
    };
    let peer_id = chat.id();

    let dir = data_dir(&app)?;
    config::set_chat_id(&dir, &identifier).map_err(|e| e.to_string())?;
    *state.chat_id.lock() = Some(identifier);
    *state.chat_peer_id.lock() = Some(peer_id);
    ensure_db(&app, &state).await?;
    spawn_polling(app.clone());
    Ok(label)
}

#[tauri::command]
async fn list_messages(
    state: tauri::State<'_, AppState>,
    limit: Option<i64>,
) -> Result<Vec<UiMessage>, String> {
    let db = state
        .db
        .lock()
        .clone()
        .ok_or_else(|| "db not initialized".to_string())?;
    let chat = state
        .chat_id
        .lock()
        .clone()
        .ok_or_else(|| "chat_id not set".to_string())?;
    let msgs = db
        .list_messages(&chat, limit.unwrap_or(200))
        .map_err(|e| e.to_string())?;
    Ok(msgs.into_iter().map(UiMessage::from).collect())
}

#[tauri::command]
async fn send_message(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    text: String,
) -> Result<UiMessage, String> {
    let tg = state
        .tg
        .lock()
        .clone()
        .ok_or_else(|| "tg not initialized".to_string())?;
    let chat_id = state
        .chat_id
        .lock()
        .clone()
        .ok_or_else(|| "chat_id not set".to_string())?;
    let db = state
        .db
        .lock()
        .clone()
        .ok_or_else(|| "db not initialized".to_string())?;
    let chat = tg
        .resolve_chat(&chat_id)
        .await
        .map_err(|e| e.to_string())?;
    let sent = tg.send_text(&chat, &text).await.map_err(|e| e.to_string())?;
    let ts = Utc
        .timestamp_opt(sent.date().timestamp(), 0)
        .single()
        .unwrap_or_else(Utc::now);
    let id = db
        .insert_message(&chat_id, Direction::Out, &text, ts, Some(sent.id() as i64), None)
        .map_err(|e| e.to_string())?;
    let ui = UiMessage {
        id,
        direction: "out".into(),
        text,
        ts: ts.to_rfc3339(),
        read: true,
        media_kind: None,
        media_path: None,
        media_name: None,
        media_mime: None,
        media_size: None,
    };
    let _ = app.emit("linette://message", ui.clone());
    Ok(ui)
}

#[tauri::command]
async fn send_file(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    path: String,
    caption: Option<String>,
) -> Result<UiMessage, String> {
    let tg = state
        .tg
        .lock()
        .clone()
        .ok_or_else(|| "tg not initialized".to_string())?;
    let chat_id = state
        .chat_id
        .lock()
        .clone()
        .ok_or_else(|| "chat_id not set".to_string())?;
    let db = state
        .db
        .lock()
        .clone()
        .ok_or_else(|| "db not initialized".to_string())?;
    let chat = tg
        .resolve_chat(&chat_id)
        .await
        .map_err(|e| e.to_string())?;

    let src = PathBuf::from(&path);
    if !src.exists() {
        return Err(format!("file not found: {path}"));
    }
    let caption_str = caption.as_deref().unwrap_or("");

    // Copy file into local media dir so it survives even if user moves source.
    let dir = media_dir(&app)?;
    let fname = src
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| format!("upload-{}", chrono::Utc::now().timestamp_millis()));
    let stored_path = dir.join(format!("out-{}-{fname}", chrono::Utc::now().timestamp_millis()));
    std::fs::copy(&src, &stored_path).map_err(|e| e.to_string())?;

    let sent = tg
        .send_file(&chat, &src, if caption_str.is_empty() { None } else { Some(caption_str) })
        .await
        .map_err(|e| e.to_string())?;

    let mime = mime_guess::from_path(&src)
        .first_raw()
        .map(|s| s.to_string());
    let kind = match mime.as_deref() {
        Some(m) if m.starts_with("image/") && m != "image/gif" => MediaKind::Image,
        Some("image/gif") => MediaKind::Animation,
        Some(m) if m.starts_with("video/") => MediaKind::Video,
        Some(m) if m.starts_with("audio/") => MediaKind::Audio,
        _ => MediaKind::Document,
    };
    let size = std::fs::metadata(&src).ok().map(|m| m.len() as i64);

    let ts = Utc
        .timestamp_opt(sent.date().timestamp(), 0)
        .single()
        .unwrap_or_else(Utc::now);

    let media = MediaRecord {
        kind,
        path: stored_path.to_string_lossy().to_string(),
        name: Some(fname.clone()),
        mime: mime.clone(),
        size,
    };

    let id = db
        .insert_message(
            &chat_id,
            Direction::Out,
            caption_str,
            ts,
            Some(sent.id() as i64),
            Some(media),
        )
        .map_err(|e| e.to_string())?;

    let ui = UiMessage {
        id,
        direction: "out".into(),
        text: caption_str.to_string(),
        ts: ts.to_rfc3339(),
        read: true,
        media_kind: Some(kind.as_str().to_string()),
        media_path: Some(stored_path.to_string_lossy().to_string()),
        media_name: Some(fname),
        media_mime: mime,
        media_size: size,
    };
    let _ = app.emit("linette://message", ui.clone());
    Ok(ui)
}

#[tauri::command]
fn mark_read(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let db = state
        .db
        .lock()
        .clone()
        .ok_or_else(|| "db not initialized".to_string())?;
    let chat = state
        .chat_id
        .lock()
        .clone()
        .ok_or_else(|| "chat_id not set".to_string())?;
    db.mark_all_read(&chat).map_err(|e| e.to_string())
}

#[tauri::command]
fn unread_count(state: tauri::State<'_, AppState>) -> Result<i64, String> {
    let db = state.db.lock().clone();
    let chat = state.chat_id.lock().clone();
    match (db, chat) {
        (Some(db), Some(chat)) => db.unread_count(&chat).map_err(|e| e.to_string()),
        _ => Ok(0),
    }
}

#[tauri::command]
fn update_preferences(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    notif_mode: String,
    dock_hidden: bool,
) -> Result<(), String> {
    let mode = match notif_mode.as_str() {
        "off" => NotifMode::Off,
        "pulse" => NotifMode::Pulse,
        "notif" => NotifMode::Notif,
        _ => NotifMode::Both,
    };
    let dir = data_dir(&app)?;
    let mut prefs = config::get_preferences(&dir).unwrap_or_default();
    prefs.notif_mode = mode;
    prefs.dock_hidden = dock_hidden;
    config::set_preferences(&dir, &prefs).map_err(|e| e.to_string())?;
    *state.prefs.lock() = prefs;
    Ok(())
}

#[tauri::command]
async fn logout(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    let tg = { state.tg.lock().clone() };
    if let Some(tg) = tg {
        let _ = tg.logout().await;
    }
    let dir = data_dir(&app)?;
    config::clear_all(&dir).map_err(|e| e.to_string())?;
    *state.tg.lock() = None;
    *state.db.lock() = None;
    *state.chat_id.lock() = None;
    *state.chat_peer_id.lock() = None;
    *state.polling.lock() = false;
    Ok(())
}

fn spawn_polling(app: tauri::AppHandle) {
    tokio::spawn(async move {
        let state = app.state::<AppState>();
        {
            let mut p = state.polling.lock();
            if *p {
                return;
            }
            *p = true;
        }

        loop {
            let tg = state.tg.lock().clone();
            let db = state.db.lock().clone();
            let chat = state.chat_id.lock().clone();
            let peer_id = *state.chat_peer_id.lock();
            let running = *state.polling.lock();
            if !running {
                break;
            }
            let (Some(tg), Some(db), Some(chat)) = (tg, db, chat) else {
                break;
            };

            let update = match tg.next_update().await {
                Ok(u) => u,
                Err(e) => {
                    eprintln!("[poll] next_update: {e}");
                    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                    continue;
                }
            };

            let msg = match update {
                Update::NewMessage(m) => Some(m),
                Update::MessageEdited(m) => Some(m),
                other => {
                    eprintln!("[poll] update kind ignored: {other:?}");
                    None
                }
            };
            let Some(msg) = msg else { continue };
            eprintln!(
                "[poll] msg chat_id={} outgoing={} text={:?}",
                msg.chat().id(),
                msg.outgoing(),
                msg.text()
            );
            if msg.outgoing() {
                continue;
            }
            if let Some(target_id) = peer_id {
                if msg.chat().id() != target_id {
                    eprintln!(
                        "[poll] skip: chat {} != target {}",
                        msg.chat().id(),
                        target_id
                    );
                    continue;
                }
            }
            let text = msg.text().to_string();
            let has_media = msg.media().is_some();
            if text.is_empty() && !has_media {
                continue;
            }
            let ts = Utc
                .timestamp_opt(msg.date().timestamp(), 0)
                .single()
                .unwrap_or_else(Utc::now);

            // If there's media, download it.
            let mut media_record: Option<MediaRecord> = None;
            if let Some(media) = msg.media() {
                let kind_str = classify_media(&media);
                let kind = MediaKind::from_str(kind_str).unwrap_or(MediaKind::Document);
                let name = media_filename(&media);
                let mime = media_mime(&media);
                let size = media_size(&media);
                let dir = match media_dir(&app) {
                    Ok(d) => d,
                    Err(_) => continue,
                };
                let ext = name
                    .as_deref()
                    .and_then(|n| std::path::Path::new(n).extension())
                    .map(|e| e.to_string_lossy().to_string())
                    .unwrap_or_else(|| {
                        mime.as_deref().map(extension_for_mime).unwrap_or("bin").to_string()
                    });
                let fname = name.clone().unwrap_or_else(|| {
                    format!("in-{}.{ext}", chrono::Utc::now().timestamp_millis())
                });
                let dest = dir.join(format!(
                    "in-{}-{}-{fname}",
                    msg.id(),
                    chrono::Utc::now().timestamp_millis()
                ));
                match tg.download_media(&msg, &dest).await {
                    Ok(true) => {
                        media_record = Some(MediaRecord {
                            kind,
                            path: dest.to_string_lossy().to_string(),
                            name: Some(fname),
                            mime,
                            size,
                        });
                    }
                    Ok(false) => {}
                    Err(e) => eprintln!("[poll] download_media failed: {e}"),
                }
            }

            let id = db
                .insert_message(
                    &chat,
                    Direction::In,
                    &text,
                    ts,
                    Some(msg.id() as i64),
                    media_record.clone(),
                )
                .unwrap_or(0);

            let ui = UiMessage {
                id,
                direction: "in".into(),
                text: text.clone(),
                ts: ts.to_rfc3339(),
                read: false,
                media_kind: media_record.as_ref().map(|m| m.kind.as_str().to_string()),
                media_path: media_record.as_ref().map(|m| m.path.clone()),
                media_name: media_record.as_ref().and_then(|m| m.name.clone()),
                media_mime: media_record.as_ref().and_then(|m| m.mime.clone()),
                media_size: media_record.as_ref().and_then(|m| m.size),
            };
            let _ = app.emit("linette://message", ui);

            let mode = state.prefs.lock().notif_mode;
            if matches!(mode, NotifMode::Notif | NotifMode::Both) {
                let preview = if !text.is_empty() {
                    if text.chars().count() > 140 {
                        text.chars().take(140).collect::<String>() + "…"
                    } else {
                        text.clone()
                    }
                } else if let Some(ref m) = media_record {
                    format!("Sent {}", m.kind.as_str())
                } else {
                    String::from("New message")
                };
                let _ = app
                    .notification()
                    .builder()
                    .title("Hermes")
                    .body(preview)
                    .show();
            }
        }

        *state.polling.lock() = false;
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            resize_anchored,
            open_devtools,
            focus_window,
            quit_app,
            get_config_status,
            login_send_code,
            login_submit_code,
            login_submit_2fa,
            set_hermes_chat,
            list_messages,
            send_message,
            send_file,
            mark_read,
            unread_count,
            update_preferences,
            logout,
        ])
        .setup(|app| {
            let state = app.state::<AppState>();
            if let Ok(dir) = app.path().app_data_dir() {
                std::fs::create_dir_all(&dir).ok();
                if let Ok(p) = config::get_preferences(&dir) {
                    *state.prefs.lock() = p;
                }
            }

            if let Some(window) = app.get_webview_window("main") {
                let scale = window.scale_factor().unwrap_or(1.0);
                if let Ok(Some(monitor)) = window.current_monitor() {
                    let mon_pos = monitor.position();
                    let mon_size = monitor.size();
                    let win_size = window
                        .outer_size()
                        .unwrap_or(tauri::PhysicalSize::new(128, 128));
                    let margin_px = (24.0 * scale) as i32;
                    let dock_margin_px = (80.0 * scale) as i32;
                    let x = mon_pos.x + mon_size.width as i32
                        - win_size.width as i32
                        - margin_px;
                    let y = mon_pos.y + mon_size.height as i32
                        - win_size.height as i32
                        - dock_margin_px;
                    let _ = window.set_position(PhysicalPosition::new(x, y));
                }
            }

            // If session + chat already configured, boot poller eagerly.
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let st = app_handle.state::<AppState>();
                let Ok(tg) = ensure_tg(&app_handle, &st).await else { return };
                if !tg.is_authorized().await.unwrap_or(false) {
                    return;
                }
                let dir = match data_dir(&app_handle) {
                    Ok(d) => d,
                    Err(_) => return,
                };
                if let Some(chat) = config::get_chat_id(&dir).ok().flatten() {
                    if let Ok(chat_obj) = tg.resolve_chat(&chat).await {
                        *st.chat_id.lock() = Some(chat.clone());
                        *st.chat_peer_id.lock() = Some(chat_obj.id());
                    }
                    let _ = ensure_db(&app_handle, &st).await;
                    spawn_polling(app_handle.clone());
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
