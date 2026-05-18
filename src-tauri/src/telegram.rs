use anyhow::{anyhow, Context, Result};
use grammers_client::types::media::Uploaded;
use grammers_client::types::{
    Chat, Downloadable, InputMessage, LoginToken, Media, Message, PasswordToken,
};
use grammers_client::{Client, Config, InitParams, SignInError, Update};
use grammers_session::Session;
use parking_lot::Mutex;
use std::path::{Path, PathBuf};

const API_ID: &str = env!("TG_API_ID");
const API_HASH: &str = env!("TG_API_HASH");

fn api_id() -> i32 {
    API_ID
        .parse()
        .expect("TG_API_ID must be an integer (set in .env)")
}

pub struct TgClient {
    inner: Client,
    session_path: PathBuf,
    pending_login: Mutex<Option<LoginToken>>,
    pending_password: Mutex<Option<PasswordToken>>,
}

pub enum SendCodeOutcome {
    NeedsCode,
    AlreadyAuthed,
}

pub enum SignInOutcome {
    Authorized,
    Needs2fa,
}

impl TgClient {
    pub async fn connect(session_path: PathBuf) -> Result<Self> {
        if let Some(parent) = session_path.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        let session = Session::load_file_or_create(&session_path)
            .with_context(|| format!("load session {session_path:?}"))?;
        let client = Client::connect(Config {
            session,
            api_id: api_id(),
            api_hash: API_HASH.to_string(),
            params: InitParams {
                catch_up: true,
                ..Default::default()
            },
        })
        .await
        .context("Client::connect")?;
        Ok(Self {
            inner: client,
            session_path,
            pending_login: Mutex::new(None),
            pending_password: Mutex::new(None),
        })
    }

    pub async fn is_authorized(&self) -> Result<bool> {
        Ok(self.inner.is_authorized().await?)
    }

    pub async fn save_session(&self) -> Result<()> {
        self.inner
            .session()
            .save_to_file(&self.session_path)
            .with_context(|| format!("save session {:?}", self.session_path))?;
        Ok(())
    }

    pub async fn send_code(&self, phone: &str) -> Result<SendCodeOutcome> {
        if self.is_authorized().await? {
            return Ok(SendCodeOutcome::AlreadyAuthed);
        }
        let token = self
            .inner
            .request_login_code(phone)
            .await
            .context("request_login_code")?;
        *self.pending_login.lock() = Some(token);
        Ok(SendCodeOutcome::NeedsCode)
    }

    pub async fn sign_in_with_code(&self, code: &str) -> Result<SignInOutcome> {
        let token = self
            .pending_login
            .lock()
            .take()
            .ok_or_else(|| anyhow!("no pending login — call send_code first"))?;
        match self.inner.sign_in(&token, code).await {
            Ok(_user) => {
                self.save_session().await?;
                Ok(SignInOutcome::Authorized)
            }
            Err(SignInError::PasswordRequired(p)) => {
                *self.pending_password.lock() = Some(p);
                Ok(SignInOutcome::Needs2fa)
            }
            Err(SignInError::SignUpRequired { .. }) => {
                Err(anyhow!("account does not exist on Telegram"))
            }
            Err(e) => Err(anyhow!("sign-in failed: {e}")),
        }
    }

    pub async fn submit_2fa(&self, password: &str) -> Result<()> {
        let token = self
            .pending_password
            .lock()
            .take()
            .ok_or_else(|| anyhow!("no pending 2fa — call sign_in_with_code first"))?;
        self.inner
            .check_password(token, password)
            .await
            .context("check_password")?;
        self.save_session().await?;
        Ok(())
    }

    pub async fn logout(&self) -> Result<()> {
        let _ = self.inner.sign_out_disconnect().await;
        let _ = std::fs::remove_file(&self.session_path);
        Ok(())
    }

    pub async fn me_label(&self) -> Result<String> {
        let me = self.inner.get_me().await?;
        Ok(me
            .username()
            .map(|u| format!("@{u}"))
            .unwrap_or_else(|| me.first_name().to_string()))
    }

    /// Resolve `@username` / `https://t.me/...` / bot username into a Chat.
    /// Numeric IDs aren't directly resolvable via MTProto without an
    /// access_hash, so prefer usernames.
    pub async fn resolve_chat(&self, identifier: &str) -> Result<Chat> {
        let id = identifier.trim();
        let username = id
            .trim_start_matches('@')
            .trim_start_matches("https://t.me/")
            .trim_start_matches("http://t.me/");
        self.inner
            .resolve_username(username)
            .await?
            .ok_or_else(|| anyhow!("could not resolve {id}"))
    }

    pub async fn send_text(&self, chat: &Chat, text: &str) -> Result<Message> {
        self.inner
            .send_message(chat, text)
            .await
            .context("send_message")
    }

    pub async fn send_file(
        &self,
        chat: &Chat,
        path: &Path,
        caption: Option<&str>,
    ) -> Result<Message> {
        let uploaded: Uploaded = self
            .inner
            .upload_file(path)
            .await
            .with_context(|| format!("upload {path:?}"))?;
        let caption_text = caption.unwrap_or("");
        let msg = InputMessage::text(caption_text).file(uploaded);
        self.inner
            .send_message(chat, msg)
            .await
            .context("send_message(file)")
    }

    /// Download media attached to a message to `dest_path`. Returns false if
    /// the message has no downloadable media.
    pub async fn download_media(&self, msg: &Message, dest_path: &Path) -> Result<bool> {
        let Some(media) = msg.media() else {
            return Ok(false);
        };
        if let Some(parent) = dest_path.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        let downloadable = Downloadable::Media(media);
        self.inner
            .download_media(&downloadable, dest_path)
            .await
            .with_context(|| format!("download_media -> {dest_path:?}"))?;
        Ok(true)
    }

    pub async fn next_update(&self) -> Result<Update> {
        Ok(self.inner.next_update().await?)
    }

    pub fn handle(&self) -> Client {
        self.inner.clone()
    }
}

pub fn classify_media(m: &Media) -> &'static str {
    match m {
        Media::Photo(_) => "image",
        Media::Sticker(_) => "sticker",
        Media::Document(d) => {
            let mime = d.mime_type().unwrap_or("");
            if mime.starts_with("image/gif") {
                "animation"
            } else if mime.starts_with("image/") {
                "image"
            } else if mime.starts_with("video/") {
                "video"
            } else if mime.starts_with("audio/") {
                if mime == "audio/ogg" { "voice" } else { "audio" }
            } else {
                "document"
            }
        }
        _ => "document",
    }
}

pub fn media_filename(m: &Media) -> Option<String> {
    match m {
        Media::Document(d) => Some(d.name().to_string()).filter(|s| !s.is_empty()),
        _ => None,
    }
}

pub fn media_mime(m: &Media) -> Option<String> {
    match m {
        Media::Document(d) => d.mime_type().map(|s| s.to_string()),
        _ => None,
    }
}

pub fn media_size(m: &Media) -> Option<i64> {
    match m {
        Media::Document(d) => Some(d.size()),
        _ => None,
    }
}
