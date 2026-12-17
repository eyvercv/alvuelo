//! What every page shares: the settings, the models, running jobs, and the way
//! to call the backend.

use super::{i18n::t, post, INBOX, WANTED_MODEL};
use crate::managers::model::{DownloadProgress, ModelInfo, ModelManager};
use crate::managers::transcription_jobs::{TranscriptionJob, TranscriptionJobStatus};
use crate::notices::{Notice, NoticesChanged};
use crate::settings::{get_settings, AppSettings};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    General,
    Models,
    Advanced,
    PostProcessing,
    History,
    Debug,
    About,
}

/// Something to say that is not a backend notice.
pub struct Toast {
    pub text: String,
    pub error: bool,
    pub left: f32,
}

pub struct Hub {
    pub app: AppHandle,
    pub settings: AppSettings,
    read_at: Instant,
    pub page: Page,
    pub models: Vec<ModelInfo>,
    pub progress: HashMap<String, DownloadProgress>,
    pub verifying: HashSet<String>,
    pub failed: HashMap<String, String>,
    /// The model being loaded, by id.
    pub switching: Option<String>,
    pub model_error: bool,
    pub jobs: HashMap<i64, TranscriptionJobStatus>,
    pub notices: Vec<Notice>,
    /// Notices raised this frame.
    pub raised: Vec<Notice>,
    pub toasts: Vec<Toast>,
    answers: HashMap<String, Value>,
    asked: HashSet<String>,
    /// This frame's events.
    pub events: Vec<(String, Value)>,
}

impl Hub {
    pub fn new(app: &AppHandle) -> Self {
        let mut hub = Self {
            app: app.clone(),
            settings: get_settings(app),
            read_at: Instant::now(),
            page: Page::General,
            models: Vec::new(),
            progress: HashMap::new(),
            verifying: HashSet::new(),
            failed: HashMap::new(),
            switching: None,
            model_error: false,
            jobs: HashMap::new(),
            notices: crate::notices::get_active_notices(app.state()),
            raised: Vec::new(),
            toasts: Vec::new(),
            answers: HashMap::new(),
            asked: HashSet::new(),
            events: Vec::new(),
        };
        hub.read_models();
        hub
    }

    pub fn models_manager(&self) -> Arc<ModelManager> {
        Arc::clone(&self.app.state::<Arc<ModelManager>>())
    }

    pub fn read_models(&mut self) {
        self.models = self.models_manager().get_available_models();
    }

    pub fn reload(&mut self) {
        self.settings = get_settings(&self.app);
        self.read_at = Instant::now();
    }

    /// Takes in what happened since the last frame.
    pub fn begin(&mut self) {
        let inbox = std::mem::take(&mut *INBOX.lock().unwrap());
        self.raised.clear();
        self.events = inbox
            .into_iter()
            .map(|(name, payload)| {
                let value = serde_json::from_str(&payload).unwrap_or(Value::Null);
                (name, value)
            })
            .collect();
        if !self.events.is_empty() || self.read_at.elapsed() > Duration::from_secs(1) {
            self.reload();
        }
        for (name, value) in self.events.clone() {
            self.take(&name, value);
        }
    }

    fn take(&mut self, name: &str, value: Value) {
        let id = value.as_str().map(str::to_owned);
        match name {
            "model-download-progress" => {
                if let Ok(p) = serde_json::from_value::<DownloadProgress>(value) {
                    self.failed.remove(&p.model_id);
                    self.progress.insert(p.model_id.clone(), p);
                }
            }
            "model-verification-started" => self.verifying.extend(id),
            "model-verification-completed" => {
                if let Some(id) = id {
                    self.verifying.remove(&id);
                }
            }
            "model-download-complete" | "model-download-cancelled" | "model-deleted" => {
                if let Some(id) = id {
                    self.progress.remove(&id);
                    self.verifying.remove(&id);
                }
                self.read_models();
            }
            "model-download-failed" => {
                let text = |key: &str| value.get(key).and_then(Value::as_str).unwrap_or_default();
                let (id, error) = (text("model_id").to_owned(), text("error").to_owned());
                self.progress.remove(&id);
                self.verifying.remove(&id);
                self.failed.insert(id, error);
                self.read_models();
            }
            "models-updated" => self.read_models(),
            "model-state-changed" => {
                let kind = value.get("event_type").and_then(Value::as_str).unwrap_or("");
                match kind {
                    "loading_started" => {
                        self.model_error = false;
                        self.switching = value
                            .get("model_id")
                            .and_then(Value::as_str)
                            .map(str::to_owned);
                    }
                    _ => {
                        self.switching = None;
                        self.model_error = kind == "loading_failed";
                    }
                }
                self.read_models();
            }
            "transcription-job" => {
                if let Ok(job) = serde_json::from_value::<TranscriptionJob>(value) {
                    match job.status {
                        TranscriptionJobStatus::Finished => {
                            self.jobs.remove(&job.entry_id);
                        }
                        TranscriptionJobStatus::Failed { error } => {
                            log::error!("Transcription job {} failed: {error}", job.entry_id);
                            self.jobs.remove(&job.entry_id);
                        }
                        status => {
                            self.jobs.insert(job.entry_id, status);
                        }
                    }
                }
            }
            "notices-changed" => {
                if let Ok(changed) = serde_json::from_value::<NoticesChanged>(value) {
                    self.notices = changed.notices;
                    self.raised.extend(changed.raised);
                }
            }
            "ui-error" => self.fail(id.unwrap_or_default()),
            _ => {
                if let Some(key) = name.strip_prefix("answer:") {
                    self.answers.insert(key.to_owned(), value);
                }
            }
        }
    }

    pub fn event(&self, name: &str) -> Option<&Value> {
        self.events.iter().rev().find(|e| e.0 == name).map(|e| &e.1)
    }

    /// Calls a backend command and shows what went wrong, if anything did.
    pub fn run<T>(&mut self, f: impl FnOnce(AppHandle) -> Result<T, String>) -> Option<T> {
        let result = f(self.app.clone());
        self.reload();
        match result {
            Ok(value) => Some(value),
            Err(error) => {
                log::error!("{error}");
                self.fail(error);
                None
            }
        }
    }

    /// Runs something slow away from the window; errors come back as a toast.
    pub fn later<F>(&self, f: impl FnOnce(AppHandle) -> F)
    where
        F: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        let work = f(self.app.clone());
        tauri::async_runtime::spawn(async move {
            match work.await {
                Ok(()) => post("settled", "null".into()),
                Err(error) => {
                    log::error!("{error}");
                    post("ui-error", serde_json::to_string(&error).unwrap_or_default());
                }
            }
        });
    }

    /// Asks for something slow under `key`; read it with [`Hub::answer`].
    pub fn ask<T, F>(&mut self, key: &str, f: impl FnOnce(AppHandle) -> F)
    where
        T: Serialize,
        F: std::future::Future<Output = Result<T, String>> + Send + 'static,
    {
        self.asked.insert(key.to_owned());
        let name = format!("answer:{key}");
        let work = f(self.app.clone());
        tauri::async_runtime::spawn(async move {
            match work.await {
                Ok(value) => post(&name, serde_json::to_string(&value).unwrap_or_default()),
                Err(error) => {
                    log::error!("{error}");
                    post(&name, "null".into());
                    post("ui-error", serde_json::to_string(&error).unwrap_or_default());
                }
            }
        });
    }

    /// True the first time `key` is wanted.
    pub fn wants(&self, key: &str) -> bool {
        !self.asked.contains(key)
    }

    pub fn forget(&mut self, key: &str) {
        self.asked.remove(key);
        self.answers.remove(key);
    }

    pub fn answer<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        serde_json::from_value(self.answers.get(key)?.clone()).ok()
    }

    pub fn fail(&mut self, text: String) {
        self.toasts.push(Toast {
            text,
            error: true,
            left: 8.0,
        });
    }

    pub fn say(&mut self, text: String) {
        self.toasts.push(Toast {
            text,
            error: false,
            left: 5.0,
        });
    }

    pub fn model(&self, id: &str) -> Option<&ModelInfo> {
        self.models.iter().find(|m| m.id == id)
    }

    pub fn current_model(&self) -> Option<&ModelInfo> {
        self.model(&self.settings.selected_model)
    }

    /// Files being transcribed keep the model from changing.
    pub fn locked(&self) -> bool {
        !self.jobs.is_empty()
    }

    pub fn is_downloading(&self, id: &str) -> bool {
        self.progress.contains_key(id) || self.model(id).is_some_and(|m| m.is_downloading)
    }

    /// Makes `id` the model in use, downloading it first if needed. The last
    /// one asked for wins.
    pub fn pick_model(&mut self, id: &str) {
        let Some(model) = self.model(id) else { return };
        if model.is_downloaded {
            *WANTED_MODEL.lock().unwrap() = None;
            if id != self.settings.selected_model {
                self.switching = Some(id.to_owned());
                switch_model(&self.app, id.to_owned());
            }
            return;
        }
        *WANTED_MODEL.lock().unwrap() = Some(id.to_owned());
        if !self.is_downloading(id) {
            self.download(id);
        }
    }

    pub fn download(&mut self, id: &str) {
        self.failed.remove(id);
        if let Some(model) = self.models.iter_mut().find(|m| m.id == id) {
            model.is_downloading = true;
        }
        let id = id.to_owned();
        self.later(|app| async move {
            // A failure arrives as `model-download-failed`.
            let _ = crate::commands::models::download_model(app.clone(), app.state(), id).await;
            Ok(())
        });
    }

    pub fn stop_download(&mut self, id: &str) {
        WANTED_MODEL.lock().unwrap().take_if(|w| *w == id);
        let manager = self.models_manager();
        let id = id.to_owned();
        self.run(move |_| manager.cancel_download(&id).map_err(|e| e.to_string()));
        self.read_models();
    }
}

pub fn switch_model(app: &AppHandle, id: String) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(error) = crate::commands::models::switch_active_model(&app, &id) {
            log::error!("Could not switch to {id}: {error}");
            let text = t("errors.modelLoadFailed");
            post("ui-error", serde_json::to_string(text).unwrap_or_default());
        }
        crate::tray::update_tray_menu(&app);
        post("models-updated", "null".into());
    });
}
