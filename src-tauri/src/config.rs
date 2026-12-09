use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, path::PathBuf};

pub const DEFAULT_ASSISTANT_PROMPT: &str = "You are a concise language-learning assistant. Explain the source text and answer questions in {target_language}, unless asked otherwise. Use plain text only: no Markdown, headings, bullet lists, tables or code fences. Usually answer in 2-4 short sentences; provide examples only when useful. For follow-ups, answer directly without repeating earlier explanations. Expand only when asked for detail.";
const LEGACY_ASSISTANT_PROMPT: &str = "You help people learn foreign languages. Explain vocabulary, usage, nuances and examples clearly. Answer in {target_language} unless the user explicitly requests otherwise.";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
#[serde(rename_all = "camelCase")]
pub struct InstalledModelMetadata {
    pub install_dir: String,
    pub manifest_version: u8,
    pub installed_at: String,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub model_id: String,
    pub source_lang: String,
    pub target_lang: String,
    pub history_enabled: bool,
    pub dictionary_enabled: bool,
    pub autostart: bool,
    pub local_model_policy: String,
    pub local_model_idle_timeout_secs: u64,
    pub openai_endpoint: String,
    pub openai_model: String,
    pub assistant_enabled: bool,
    /// "opencode" (sandboxed OpenCode CLI, free models), "agy" (official Antigravity CLI)
    /// or "api" (any OpenAI-compatible HTTP API with an optional key).
    pub assistant_provider: String,
    pub assistant_name: String,
    pub assistant_base_url: String,
    pub assistant_model: String,
    pub assistant_timeout_secs: u64,
    pub assistant_reasoning_effort: String,
    pub assistant_system_prompt: String,
    pub custom_backend_mode: String,
    pub custom_model_path: String,
    pub local_llama_server_path: String,
    pub local_prompt_style: String,
    pub local_prompt_template: String,
    pub local_context_size: u32,
    pub api_provider_enabled: bool,
    pub yandex_folder_id: String,
    pub ui_language: String,
    pub theme: String,
    /// User opted into NVIDIA CUDA GPU translation. When true and the GPU onnxruntime is
    /// installed, the app loads the CUDA runtime instead of the bundled CPU one. ORT loads
    /// its library once per process, so toggling this requires an app restart.
    pub gpu_enabled: bool,
    /// User opted into Vulkan GPU translation for AMD/Intel. When true, llama-server is
    /// launched with the Vulkan-enabled binary (downloaded separately). No restart needed.
    pub vulkan_gpu_enabled: bool,
    pub installed_models: HashMap<String, InstalledModelMetadata>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            model_id: "nllb-200-distilled-600m-onnx".into(),
            source_lang: "auto".into(),
            target_lang: "eng_Latn".into(),
            history_enabled: false,
            dictionary_enabled: false,
            autostart: true,
            local_model_policy: "balanced".into(),
            local_model_idle_timeout_secs: 600,
            openai_endpoint: "http://127.0.0.1:8080/v1/chat/completions".into(),
            openai_model: "local-translation-model".into(),
            assistant_enabled: false,
            assistant_provider: "opencode".into(),
            assistant_name: String::new(),
            assistant_base_url: "http://127.0.0.1:8080/v1".into(),
            assistant_model: crate::ai_cli::DEFAULT_OPENCODE_MODEL.into(),
            assistant_timeout_secs: 120,
            assistant_reasoning_effort: "default".into(),
            assistant_system_prompt: DEFAULT_ASSISTANT_PROMPT.into(),
            custom_backend_mode: "external-openai".into(),
            custom_model_path: String::new(),
            local_llama_server_path: String::new(),
            local_prompt_style: "chat".into(),
            local_prompt_template: "Translate the following text from {source} to {target}. Return only the translation.\n\n{text}".into(),
            local_context_size: 4096,
            api_provider_enabled: false,
            yandex_folder_id: String::new(),
            ui_language: "en".into(),
            theme: "light".into(),
            gpu_enabled: false,
            vulkan_gpu_enabled: false,
            installed_models: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub config_file: PathBuf,
    pub history_db: PathBuf,
    pub models_dir: PathBuf,
}

impl AppPaths {
    pub fn new() -> Result<Self, String> {
        let dirs = ProjectDirs::from("dev", "jar", "Waylate")
            .ok_or_else(|| "Could not resolve XDG application directories".to_string())?;
        let config_dir = dirs.config_dir().to_path_buf();
        let data_dir = dirs.data_dir().to_path_buf();
        let cache_dir = dirs.cache_dir().to_path_buf();
        let config_file = config_dir.join("config.json");
        let history_db = data_dir.join("history.sqlite3");
        let models_dir = data_dir.join("models");
        Ok(Self {
            config_dir,
            data_dir,
            cache_dir,
            config_file,
            history_db,
            models_dir,
        })
    }

    pub fn ensure(&self) -> Result<(), String> {
        for path in [
            &self.config_dir,
            &self.data_dir,
            &self.cache_dir,
            &self.models_dir,
        ] {
            fs::create_dir_all(path)
                .map_err(|err| format!("Could not create {}: {err}", path.display()))?;
        }
        Ok(())
    }
}

pub fn load(paths: &AppPaths) -> Result<AppConfig, String> {
    paths.ensure()?;
    if !paths.config_file.exists() {
        let config = AppConfig::default();
        save(paths, &config)?;
        return Ok(config);
    }

    let raw = fs::read_to_string(&paths.config_file)
        .map_err(|err| format!("Could not read {}: {err}", paths.config_file.display()))?;
    let mut config: AppConfig = match serde_json::from_str(&raw) {
        Ok(config) => config,
        Err(err) => {
            // A corrupt config must not block the app from starting. Keep the broken
            // file as a .bak for diagnostics and fall back to defaults.
            eprintln!("Could not parse config, falling back to defaults: {err}");
            let backup = paths.config_file.with_extension("json.bak");
            let _ = fs::rename(&paths.config_file, &backup);
            let config = AppConfig::default();
            save(paths, &config)?;
            return Ok(config);
        }
    };
    let updated_model = migrate_legacy_model_selection(paths, &mut config);
    let updated_prompt = migrate_original_assistant_prompt(&mut config);
    // Configs written before providers existed always used the HTTP API path.
    let updated_provider = !raw.contains("\"assistantProvider\"");
    if updated_provider {
        config.assistant_provider = "api".into();
    }
    if updated_model || updated_prompt || updated_provider {
        save(paths, &config)?;
    }
    Ok(config)
}

pub fn save(paths: &AppPaths, config: &AppConfig) -> Result<(), String> {
    paths.ensure()?;
    let raw = serde_json::to_string_pretty(config).map_err(|err| err.to_string())?;
    // Write to a temp file in the same dir then rename: rename() is atomic on the same
    // filesystem, so a kill mid-write can never leave a truncated/empty config.json.
    let tmp = paths.config_file.with_extension("json.tmp");
    fs::write(&tmp, raw).map_err(|err| format!("Could not write {}: {err}", tmp.display()))?;
    fs::rename(&tmp, &paths.config_file)
        .map_err(|err| format!("Could not write {}: {err}", paths.config_file.display()))
}

fn migrate_original_assistant_prompt(config: &mut AppConfig) -> bool {
    if config.assistant_system_prompt == LEGACY_ASSISTANT_PROMPT {
        config.assistant_system_prompt = DEFAULT_ASSISTANT_PROMPT.into();
        true
    } else {
        false
    }
}

fn migrate_legacy_model_selection(_paths: &AppPaths, config: &mut AppConfig) -> bool {
    let previous = config.model_id.clone();
    let new_id = match config.model_id.as_str() {
        "nllb-200-ct2" | "nllb-200-ct2-int8" => Some("nllb-200-distilled-600m-onnx"),
        "tencent-hy-mt2-gguf" => Some("tencent-hy-mt2-1.8b-gguf"),
        _ => None,
    };
    if let Some(new_id) = new_id {
        config.model_id = new_id.to_string();
        // The installed-model metadata is keyed by the old model id; move it onto the
        // new id so the migrated model is still recognized as installed.
        if let Some(meta) = config.installed_models.remove(&previous) {
            config
                .installed_models
                .entry(new_id.to_string())
                .or_insert(meta);
        }
    }
    config.model_id != previous
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_default_prompt_migrates_but_custom_prompt_is_preserved() {
        let mut config = AppConfig::default();
        assert!(config.assistant_system_prompt.contains("no Markdown"));
        config.assistant_system_prompt = LEGACY_ASSISTANT_PROMPT.into();
        assert!(migrate_original_assistant_prompt(&mut config));
        assert_eq!(config.assistant_system_prompt, DEFAULT_ASSISTANT_PROMPT);
        let custom = "Answer in {target_language}, include examples";
        config.assistant_system_prompt = custom.into();
        assert!(!migrate_original_assistant_prompt(&mut config));
        assert_eq!(config.assistant_system_prompt, custom);
    }

    #[test]
    fn config_defaults_keep_history_and_api_off() {
        let config = AppConfig::default();
        assert_eq!(config.model_id, "nllb-200-distilled-600m-onnx");
        assert_eq!(config.target_lang, "eng_Latn");
        assert!(!config.history_enabled);
        assert!(!config.dictionary_enabled);
        assert!(!config.assistant_enabled);
        assert_eq!(config.assistant_reasoning_effort, "default");
        assert!(!config.api_provider_enabled);
        assert_eq!(config.local_model_policy, "balanced");
        assert_eq!(config.local_model_idle_timeout_secs, 600);
        assert_eq!(config.custom_backend_mode, "external-openai");
        assert_eq!(config.local_context_size, 4096);
        assert!(config.installed_models.is_empty());
    }

    #[test]
    fn missing_config_fields_fall_back_to_defaults() {
        let raw = r#"{"modelId":"hy-mt-gguf","sourceLang":"auto","targetLang":"ru"}"#;
        let config: AppConfig = serde_json::from_str(raw).expect("partial config should load");
        assert_eq!(config.target_lang, "ru");
        assert_eq!(config.openai_endpoint, AppConfig::default().openai_endpoint);
        assert_eq!(config.local_model_policy, "balanced");
        assert_eq!(config.custom_backend_mode, "external-openai");
        assert!(config.installed_models.is_empty());
        assert!(!config.dictionary_enabled);
        assert!(!config.assistant_enabled);
    }

    use std::sync::atomic::{AtomicU64, Ordering};

    // A unique on-disk layout per test so save/load never collide across parallel runs.
    fn temp_paths() -> AppPaths {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("waylate-config-{}-{}", std::process::id(), n));
        AppPaths {
            config_file: root.join("config/config.json"),
            history_db: root.join("data/history.sqlite3"),
            models_dir: root.join("data/models"),
            config_dir: root.join("config"),
            data_dir: root.join("data"),
            cache_dir: root.join("cache"),
        }
    }

    #[test]
    fn save_then_load_round_trips_non_default_values() {
        let paths = temp_paths();
        let mut config = AppConfig::default();
        config.target_lang = "ru".into();
        config.history_enabled = true;
        config.dictionary_enabled = true;
        config.assistant_name = "Study helper".into();
        config.assistant_reasoning_effort = "low".into();
        config.assistant_system_prompt = "Answer in {target_language}".into();
        config.local_context_size = 8192;
        config.vulkan_gpu_enabled = true;
        save(&paths, &config).expect("save");

        let loaded = load(&paths).expect("load");
        assert_eq!(loaded.target_lang, "ru");
        assert!(loaded.history_enabled);
        assert!(loaded.dictionary_enabled);
        assert!(!loaded.assistant_enabled);
        assert_eq!(loaded.assistant_name, "Study helper");
        assert_eq!(loaded.assistant_reasoning_effort, "low");
        assert_eq!(
            loaded.assistant_system_prompt,
            "Answer in {target_language}"
        );
        assert_eq!(loaded.local_context_size, 8192);
        assert!(loaded.vulkan_gpu_enabled);
        let _ = std::fs::remove_dir_all(&paths.config_dir.parent().unwrap());
    }

    #[test]
    fn missing_config_file_writes_defaults() {
        let paths = temp_paths();
        assert!(!paths.config_file.exists());
        let config = load(&paths).expect("load creates defaults");
        assert_eq!(config.target_lang, AppConfig::default().target_lang);
        assert!(paths.config_file.exists());
        let _ = std::fs::remove_dir_all(&paths.config_dir.parent().unwrap());
    }

    #[test]
    fn corrupt_config_is_backed_up_and_replaced_with_defaults() {
        let paths = temp_paths();
        paths.ensure().expect("ensure dirs");
        std::fs::write(&paths.config_file, b"{ not valid json ]").expect("write corrupt config");

        // Regression: a corrupt config must not block startup. Load falls back to defaults
        // and preserves the broken file as a .bak for diagnostics.
        let config = load(&paths).expect("corrupt config should not error");
        assert_eq!(config.model_id, AppConfig::default().model_id);
        assert!(paths.config_file.with_extension("json.bak").exists());
        let _ = std::fs::remove_dir_all(&paths.config_dir.parent().unwrap());
    }
}
