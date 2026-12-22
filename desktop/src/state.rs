use mediabot_core::{
    db::Db, media::MediaInfo, opensubtitles::OpenSubtitles, ops, tmdb::Tmdb, CancellationToken, Error, Result,
};
use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex},
};

pub const SECRETS: &[&str] = &["tmdbKey", "osKey", "osUser", "osPass"];
const SERVICE: &str = "MediaBot";

pub struct App {
    pub db: Arc<Db>,
    pub jobs: Mutex<HashMap<String, CancellationToken>>,
    pub probes: Mutex<HashMap<String, MediaInfo>>,
    pub interrupted: Vec<i64>,
    tmdb: Mutex<Option<Arc<Tmdb>>>,
    os: Mutex<Option<Arc<OpenSubtitles>>>,
    /// Set in portable/test mode (MEDIABOT_DATA): the Windows credential store is not touched.
    memory: Option<Mutex<HashMap<String, String>>>,
}

impl App {
    pub fn new(dir: &Path) -> Result<Self> {
        let db = Arc::new(Db::open(&dir.join("mediabot.db"))?);
        let interrupted = ops::recover(&db)?;
        let memory = std::env::var_os("MEDIABOT_DATA").map(|_| {
            Mutex::new(
                SECRETS
                    .iter()
                    .filter_map(|k| {
                        Some((k.to_string(), std::env::var(format!("MEDIABOT_{}", k.to_uppercase())).ok()?))
                    })
                    .collect(),
            )
        });
        Ok(App {
            db,
            jobs: Default::default(),
            probes: Default::default(),
            interrupted,
            tmdb: Default::default(),
            os: Default::default(),
            memory,
        })
    }
    pub fn secret(&self, k: &str) -> String {
        match &self.memory {
            Some(m) => m.lock().unwrap().get(k).cloned().unwrap_or_default(),
            None => keyring::Entry::new(SERVICE, k).and_then(|e| e.get_password()).unwrap_or_default(),
        }
    }
    pub fn set_secret(&self, k: &str, v: &str) -> Result<()> {
        if !SECRETS.contains(&k) {
            return Err(Error::Other("unknown secret".into()));
        }
        match &self.memory {
            Some(m) => {
                m.lock().unwrap().insert(k.into(), v.into());
            }
            None => {
                let e = keyring::Entry::new(SERVICE, k).map_err(|e| Error::Other(e.to_string()))?;
                let r = if v.is_empty() {
                    match e.delete_credential() {
                        Err(keyring::Error::NoEntry) => Ok(()),
                        r => r,
                    }
                } else {
                    e.set_password(v)
                };
                r.map_err(|e| Error::Other(e.to_string()))?;
            }
        }
        *self.tmdb.lock().unwrap() = None;
        *self.os.lock().unwrap() = None;
        Ok(())
    }
    pub fn tmdb(&self) -> Result<Arc<Tmdb>> {
        let mut t = self.tmdb.lock().unwrap();
        if t.is_none() {
            *t = Some(Arc::new(Tmdb::new(
                &self.secret("tmdbKey"),
                self.db.clone(),
                self.test_url("MEDIABOT_TMDB_URL").as_deref(),
            )?))
        }
        Ok(t.clone().unwrap())
    }
    pub fn os(&self) -> Result<Arc<OpenSubtitles>> {
        let mut t = self.os.lock().unwrap();
        if t.is_none() {
            *t = Some(Arc::new(OpenSubtitles::new(
                &self.secret("osKey"),
                &self.secret("osUser"),
                &self.secret("osPass"),
                self.test_url("MEDIABOT_OS_URL").as_deref(),
            )?))
        }
        Ok(t.clone().unwrap())
    }
    /// API hosts can only be redirected in test mode, where no stored credentials are used.
    fn test_url(&self, var: &str) -> Option<String> {
        self.memory.as_ref().and_then(|_| std::env::var(var).ok())
    }

    pub fn setting<T: serde::de::DeserializeOwned>(&self, key: &str) -> Option<T> {
        let s = self.db.get_setting("app").ok()??;
        serde_json::from_value(serde_json::from_str::<serde_json::Value>(&s).ok()?.get(key)?.clone()).ok()
    }
    pub fn job(&self, id: &str) -> Job<'_> {
        let token = CancellationToken::new();
        self.jobs.lock().unwrap().insert(id.into(), token.clone());
        Job { app: self, id: id.into(), token }
    }
}
/// Registers a cancellation token for the lifetime of a command.
pub struct Job<'a> {
    app: &'a App,
    id: String,
    pub token: CancellationToken,
}
impl Drop for Job<'_> {
    fn drop(&mut self) {
        self.app.jobs.lock().unwrap().remove(&self.id);
    }
}
