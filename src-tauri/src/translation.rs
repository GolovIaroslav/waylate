use crate::{
    config::{AppConfig, AppPaths},
    lang_detect,
    models::{catalog, EngineKind, ModelCatalogEntry, ProviderKind},
    runtime::{self, RuntimeManager},
    secrets,
};
use reqwest::{blocking::Client, Url};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

const CLOUD_API_TIMEOUT_SECS: u64 = 30;
const LOCAL_API_TIMEOUT_SECS: u64 = 120;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationRequest {
    pub text: String,
    pub source_lang: String,
    pub target_lang: String,
    pub model_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationResponse {
    pub translated_text: String,
    pub provider_label: String,
    pub warning: Option<String>,
    /// Source language used or auto-detected, in the model's UI/FLORES code format.
    #[serde(default)]
    pub detected_source_lang: Option<String>,
}

fn http_client(timeout_secs: u64) -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|err| format!("Could not initialize HTTP client: {err}"))
}

/// DeepL/Google return codes like "EN-US" or "EN"; the UI's language list keys on the
/// lowercase base code (e.g. "en"), so strip any region suffix and lowercase.
fn normalize_detected_lang(code: &str) -> String {
    code.split(['-', '_'])
        .next()
        .unwrap_or(code)
        .to_ascii_lowercase()
}

/// DeepL's `target_lang` rejects bare "EN"/"PT" and requires a regional variant;
/// `source_lang` has no such requirement. Everything else passes through unchanged.
fn deepl_target_lang(code: &str) -> String {
    match code.to_ascii_lowercase().as_str() {
        "en" => "EN-US".into(),
        "pt" => "PT-PT".into(),
        other => other.to_ascii_uppercase(),
    }
}

fn deepl_endpoint_for_key(key: &str) -> &'static str {
    if key.trim().ends_with(":fx") {
        "https://api-free.deepl.com/v2/translate"
    } else {
        "https://api.deepl.com/v2/translate"
    }
}

/// Resolve `source_lang` locally when set to `"auto"`. Returns `(resolved_code, detected_for_response)`.
fn resolve_local_source_lang(
    text: &str,
    source_lang: &str,
    model_id: &str,
) -> Result<(String, Option<String>), String> {
    if source_lang != "auto" {
        return Ok((source_lang.to_string(), None));
    }
    let detected = lang_detect::detect_for_model(text, model_id).ok_or_else(|| {
        "Could not detect source language (text has no letters). Please choose a source language."
            .to_string()
    })?;
    Ok((detected.model_code.clone(), Some(detected.ui_code)))
}

pub fn translate_with_progress(
    paths: &AppPaths,
    runtime_manager: &RuntimeManager,
    config: &AppConfig,
    request: &TranslationRequest,
    on_progress: &mut dyn FnMut(&str) -> Result<(), String>,
) -> Result<TranslationResponse, String> {
    if request.text.trim().is_empty() {
        return Err("Nothing to translate".into());
    }

    // New spec catalog takes priority — look up by EngineKind.
    if let Some(entry) = crate::models::model_catalog()
        .into_iter()
        .find(|item| item.id == request.model_id)
    {
        return match entry.engine {
            EngineKind::OnnxEncoderDecoder => crate::engines::onnx_mt::translate_with_progress(
                paths,
                &entry,
                &request.text,
                &request.source_lang,
                &request.target_lang,
                on_progress,
            )
            .map(|(translated_text, detected_source_lang)| TranslationResponse {
                translated_text,
                provider_label: "Local ONNX translation".into(),
                warning: None,
                detected_source_lang,
            }),
            EngineKind::ManagedLlamaCpp => {
                translate_spec_managed_llama(paths, runtime_manager, config, request, &entry, on_progress)
            }
            EngineKind::OpenAiCompatible => translate_openai_compatible(config, request),
            EngineKind::NetworkApi => {
                Err("Network API models are not supported in the spec catalog path.".into())
            }
        };
    }

    // Legacy catalog fallback — network providers, custom-local.
    let profile = catalog()
        .into_iter()
        .find(|item| item.id == request.model_id)
        .ok_or_else(|| format!("Unknown model profile: {}", request.model_id))?;

    match profile.provider {
        ProviderKind::OpenAiCompatible => translate_openai_compatible(config, request),
        ProviderKind::Custom => {
            translate_custom_local(paths, runtime_manager, config, request, &profile, on_progress)
        }
        ProviderKind::DeepL => translate_deepl(config, request),
        ProviderKind::Google => translate_google(config, request),
        ProviderKind::Yandex => translate_yandex(config, request),
    }
}

fn translate_spec_managed_llama(
    paths: &AppPaths,
    runtime_manager: &RuntimeManager,
    config: &AppConfig,
    request: &TranslationRequest,
    entry: &ModelCatalogEntry,
    on_progress: &mut dyn FnMut(&str) -> Result<(), String>,
) -> Result<TranslationResponse, String> {
    let model_path = resolve_spec_gguf_path(paths, entry)
        .ok_or_else(|| "This model is not installed — Download it in Settings.".to_string())?;

    let (resolved_source, detected_source_lang) =
        resolve_local_source_lang(&request.text, &request.source_lang, &entry.id)?;

    // TranslateGemma's chat template expects a structured content object carrying explicit
    // source/target language codes. A plain prompt string degrades its output, so build the
    // structured request and post it directly.
    if entry.id == "translategemma-4b-gguf" {
        let body = json!({
            "model": "managed-local-gguf",
            "messages": [{
                "role": "user",
                "content": [{
                    "type": "text",
                    "source_lang_code": resolved_source.replace('_', "-"),
                    "target_lang_code": request.target_lang.replace('_', "-"),
                    "text": request.text,
                }]
            }],
            "temperature": 0.1,
            "stream": false
        });
        let (translated, device) = runtime::translate_via_spec_llama_chat(
            runtime_manager,
            paths,
            config,
            &request.model_id,
            &model_path,
            config.local_context_size,
            body,
        )?;
        return Ok(TranslationResponse {
            translated_text: translated,
            provider_label: format!("Local GGUF ({})", device),
            warning: None,
            detected_source_lang,
        });
    }

    let template = entry
        .prompt_template
        .as_deref()
        .unwrap_or("Translate the following text from {source} to {target}. Return only the translation.\n\n{text}");

    let source_name = entry
        .languages
        .iter()
        .find(|l| l.ui_code == resolved_source)
        .and_then(|l| l.llm_language_name.as_deref())
        .unwrap_or(&resolved_source);
    let target_name = entry
        .languages
        .iter()
        .find(|l| l.ui_code == request.target_lang)
        .and_then(|l| l.llm_language_name.as_deref())
        .unwrap_or(&request.target_lang);

    let prompt = template
        .replace("{source}", source_name)
        .replace("{target}", target_name)
        .replace("{text}", &request.text);

    let context_size = config.local_context_size;

    let (translated, device) = runtime::translate_via_spec_llama(
        runtime_manager,
        paths,
        config,
        &request.model_id,
        &model_path,
        context_size,
        &entry.prompt_style,
        &prompt,
        on_progress,
    )?;

    Ok(TranslationResponse {
        translated_text: translated,
        provider_label: format!("Local GGUF ({})", device),
        warning: None,
        detected_source_lang,
    })
}

fn resolve_spec_gguf_path(
    paths: &crate::config::AppPaths,
    entry: &ModelCatalogEntry,
) -> Option<String> {
    let dir = paths.models_dir.join(&entry.id);
    for file in &entry.files {
        let p = dir.join(&file.destination);
        if p.is_file() {
            return Some(p.display().to_string());
        }
    }
    std::fs::read_dir(&dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("gguf"))
                .unwrap_or(false)
        })
        .map(|p| p.display().to_string())
}

fn translate_openai_compatible(
    config: &AppConfig,
    request: &TranslationRequest,
) -> Result<TranslationResponse, String> {
    let endpoint = if config.openai_endpoint.trim().is_empty() {
        "http://127.0.0.1:8080/v1/chat/completions"
    } else {
        config.openai_endpoint.trim()
    };
    let token = secrets::get("openai-compatible").ok();
    translate_openai_compatible_with_endpoint(config, request, endpoint, token.as_deref())
}

fn translate_openai_compatible_with_endpoint(
    config: &AppConfig,
    request: &TranslationRequest,
    endpoint: &str,
    bearer_token: Option<&str>,
) -> Result<TranslationResponse, String> {
    // A non-local endpoint sends text off the machine, so honor the "Use online APIs"
    // toggle. Local servers (localhost / loopback) stay allowed even when APIs are off.
    if !endpoint_is_local(endpoint) {
        ensure_network_enabled(config)?;
    }

    let (resolved_source, detected_source_lang) =
        resolve_local_source_lang(&request.text, &request.source_lang, &request.model_id)?;

    let prompt = format!(
        "Translate the following text from {} to {}. Return only the translation.\n\n{}",
        resolved_source, request.target_lang, request.text
    );
    let body = json!({
        "model": config.openai_model,
        "messages": [
            {"role": "system", "content": "You are a precise translation engine. Do not explain your answer."},
            {"role": "user", "content": prompt}
        ],
        "temperature": 0.1,
        "stream": false
    });

    let client = http_client(LOCAL_API_TIMEOUT_SECS)?;
    let mut builder = client.post(endpoint).json(&body);
    if let Some(key) = bearer_token.filter(|k| !k.trim().is_empty()) {
        builder = builder.bearer_auth(key);
    }

    let value: Value = builder
        .send()
        .map_err(|err| {
            format!(
                "Could not reach OpenAI-compatible server at {endpoint}: {}",
                err.without_url()
            )
        })?
        .error_for_status()
        .map_err(|err| {
            format!(
                "OpenAI-compatible translation server returned an error: {}",
                err.without_url()
            )
        })?
        .json()
        .map_err(|err| format!("Could not parse local server response: {err}"))?;

    let translated = value
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .or_else(|| value.pointer("/choices/0/text").and_then(Value::as_str))
        .ok_or_else(|| "Local server response did not contain a translation".to_string())?;

    Ok(TranslationResponse {
        translated_text: translated.trim().to_string(),
        provider_label: "OpenAI-compatible local server".into(),
        warning: None,
        detected_source_lang,
    })
}

fn translate_custom_local(
    paths: &AppPaths,
    runtime_manager: &RuntimeManager,
    config: &AppConfig,
    request: &TranslationRequest,
    profile: &crate::models::ModelProfile,
    on_progress: &mut dyn FnMut(&str) -> Result<(), String>,
) -> Result<TranslationResponse, String> {
    if profile.id != "custom-local" {
        let (translated, device, detected_source_lang) = translate_catalog_managed_gguf(
            paths,
            runtime_manager,
            config,
            request,
            profile,
            on_progress,
        )?;
        return Ok(TranslationResponse {
            translated_text: translated,
            provider_label: format!("Managed local GGUF ({device})"),
            warning: None,
            detected_source_lang,
        });
    }

    if config.custom_backend_mode == "managed-gguf" {
        let (resolved_source, detected_source_lang) =
            resolve_local_source_lang(&request.text, &request.source_lang, &request.model_id)?;
        let (translated, device) = runtime::translate_via_managed_llama(
            runtime_manager,
            paths,
            config,
            &request.model_id,
            &resolved_source,
            &request.target_lang,
            &request.text,
            on_progress,
        )?;
        return Ok(TranslationResponse {
            translated_text: translated,
            provider_label: format!("Managed local GGUF ({device})"),
            warning: None,
            detected_source_lang,
        });
    }

    translate_openai_compatible(config, request)
}

fn translate_catalog_managed_gguf(
    paths: &AppPaths,
    runtime_manager: &RuntimeManager,
    config: &AppConfig,
    request: &TranslationRequest,
    profile: &crate::models::ModelProfile,
    on_progress: &mut dyn FnMut(&str) -> Result<(), String>,
) -> Result<(String, String, Option<String>), String> {
    let model_path = runtime::resolve_catalog_gguf_path(paths, profile)
        .ok_or_else(|| "This model is not installed - Download it in Settings.".to_string())?;
    let (resolved_source, detected_source_lang) =
        resolve_local_source_lang(&request.text, &request.source_lang, &request.model_id)?;

    let mut derived = config.clone();
    derived.custom_backend_mode = "managed-gguf".into();
    derived.custom_model_path = model_path;
    if let Some(style) = &profile.managed_prompt_style {
        derived.local_prompt_style = style.clone();
    }
    if let Some(template) = &profile.managed_prompt_template {
        derived.local_prompt_template = template.clone();
    }
    if let Some(context) = profile.managed_context_size {
        derived.local_context_size = context;
    }
    let (translated, device) = runtime::translate_via_managed_llama(
        runtime_manager,
        paths,
        &derived,
        &request.model_id,
        &resolved_source,
        &request.target_lang,
        &request.text,
        on_progress,
    )?;
    Ok((translated, device, detected_source_lang))
}

fn translate_deepl(
    config: &AppConfig,
    request: &TranslationRequest,
) -> Result<TranslationResponse, String> {
    ensure_network_enabled(config)?;
    let key = secrets::get("deepl")?;
    let endpoint = deepl_endpoint_for_key(&key);
    translate_deepl_with_endpoint(request, &key, endpoint)
}

fn translate_deepl_with_endpoint(
    request: &TranslationRequest,
    key: &str,
    endpoint: &str,
) -> Result<TranslationResponse, String> {
    let target_lang = deepl_target_lang(&request.target_lang);
    let mut form = vec![
        ("text", request.text.as_str()),
        ("target_lang", target_lang.as_str()),
    ];
    if request.source_lang != "auto" {
        form.push(("source_lang", request.source_lang.as_str()));
    }

    let client = http_client(CLOUD_API_TIMEOUT_SECS)?;
    let value: Value = client
        .post(endpoint)
        .header("Authorization", format!("DeepL-Auth-Key {}", key.trim()))
        .form(&form)
        .send()
        .map_err(|err| format!("Could not reach DeepL: {}", err.without_url()))?
        .error_for_status()
        .map_err(|err| format!("DeepL returned an error: {}", err.without_url()))?
        .json()
        .map_err(|err| format!("Could not parse DeepL response: {err}"))?;

    let translated = value
        .pointer("/translations/0/text")
        .and_then(Value::as_str)
        .ok_or_else(|| "DeepL response did not contain a translation".to_string())?;
    let detected_source_lang = value
        .pointer("/translations/0/detected_source_language")
        .and_then(Value::as_str)
        .map(normalize_detected_lang);

    Ok(TranslationResponse {
        translated_text: translated.to_string(),
        provider_label: "DeepL API".into(),
        warning: Some("Text was sent to DeepL because the DeepL profile is selected.".into()),
        detected_source_lang,
    })
}

fn translate_google(
    config: &AppConfig,
    request: &TranslationRequest,
) -> Result<TranslationResponse, String> {
    ensure_network_enabled(config)?;
    let key = secrets::get("google")?;
    translate_google_with_endpoint(
        request,
        &key,
        "https://translation.googleapis.com/language/translate/v2",
    )
}

fn translate_google_with_endpoint(
    request: &TranslationRequest,
    key: &str,
    base_url: &str,
) -> Result<TranslationResponse, String> {
    // Google Translate auto-detects the language when "source" is omitted; passing
    // "auto" as a source code is rejected, so only send it for explicit languages.
    let mut form = vec![
        ("q", request.text.as_str()),
        ("target", request.target_lang.as_str()),
        ("format", "text"),
    ];
    if request.source_lang != "auto" {
        form.push(("source", request.source_lang.as_str()));
    }

    let mut url = Url::parse(base_url).map_err(|err| format!("Invalid Google Translate URL: {err}"))?;
    url.query_pairs_mut().append_pair("key", key.trim());

    let client = http_client(CLOUD_API_TIMEOUT_SECS)?;
    // Never format raw `reqwest::Error` with URL here — the URL holds `?key=...`.
    let response = client
        .post(url)
        .form(&form)
        .send()
        .map_err(|err| format!("Could not reach Google Translate: {}", err.without_url()))?;

    let status = response.status();
    if !status.is_success() {
        return Err(format!("Google Translate returned HTTP {}", status.as_u16()));
    }

    let value: Value = response
        .json()
        .map_err(|err| format!("Could not parse Google Translate response: {err}"))?;

    let translated = value
        .pointer("/data/translations/0/translatedText")
        .and_then(Value::as_str)
        .ok_or_else(|| "Google response did not contain a translation".to_string())?;
    let detected_source_lang = value
        .pointer("/data/translations/0/detectedSourceLanguage")
        .and_then(Value::as_str)
        .map(normalize_detected_lang);

    Ok(TranslationResponse {
        translated_text: translated.to_string(),
        provider_label: "Google Cloud Translate".into(),
        warning: Some("Text was sent to Google because the Google profile is selected.".into()),
        detected_source_lang,
    })
}

fn translate_yandex(
    config: &AppConfig,
    request: &TranslationRequest,
) -> Result<TranslationResponse, String> {
    ensure_network_enabled(config)?;
    let key = secrets::get("yandex")?;
    if config.yandex_folder_id.trim().is_empty() {
        return Err("Yandex Cloud Translate needs a Folder ID in Settings.".into());
    }
    translate_yandex_with_endpoint(
        request,
        &key,
        config.yandex_folder_id.trim(),
        "https://translate.api.cloud.yandex.net/translate/v2/translate",
    )
}

fn translate_yandex_with_endpoint(
    request: &TranslationRequest,
    key: &str,
    folder_id: &str,
    endpoint: &str,
) -> Result<TranslationResponse, String> {
    let mut body = json!({
        "folderId": folder_id,
        "targetLanguageCode": request.target_lang,
        "texts": [request.text],
    });
    if request.source_lang != "auto" {
        body["sourceLanguageCode"] = json!(request.source_lang);
    }

    let client = http_client(CLOUD_API_TIMEOUT_SECS)?;
    let value: Value = client
        .post(endpoint)
        .header("Authorization", format!("Api-Key {}", key.trim()))
        .json(&body)
        .send()
        .map_err(|err| format!("Could not reach Yandex Cloud Translate: {}", err.without_url()))?
        .error_for_status()
        .map_err(|err| {
            format!(
                "Yandex Cloud Translate returned an error: {}",
                err.without_url()
            )
        })?
        .json()
        .map_err(|err| format!("Could not parse Yandex Cloud Translate response: {err}"))?;

    let translated = value
        .pointer("/translations/0/text")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            "Yandex Cloud Translate response did not contain a translation".to_string()
        })?;
    let detected_source_lang = value
        .pointer("/translations/0/detectedLanguageCode")
        .and_then(Value::as_str)
        .map(normalize_detected_lang);

    Ok(TranslationResponse {
        translated_text: translated.to_string(),
        provider_label: "Yandex Cloud Translate".into(),
        warning: Some("Text was sent to Yandex because the Yandex profile is selected.".into()),
        detected_source_lang,
    })
}

/// True when the endpoint targets the local machine (loopback). Used to decide whether the
/// "Use online APIs" toggle applies — local servers never leave the machine.
fn endpoint_is_local(endpoint: &str) -> bool {
    let Ok(url) = Url::parse(endpoint.trim()) else {
        return false;
    };
    let Some(host) = url.host_str() else {
        return false;
    };
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    bare.parse::<std::net::IpAddr>()
        .is_ok_and(|ip| ip.is_loopback())
}

fn ensure_network_enabled(config: &AppConfig) -> Result<(), String> {
    if config.api_provider_enabled {
        Ok(())
    } else {
        Err("Network API providers are disabled in Settings.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn spawn_mock_http(status: u16, body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind localhost mock");
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let reason = if status == 200 { "OK" } else { "Unauthorized" };
                let resp = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        format!("http://{addr}")
    }

    #[test]
    fn endpoint_is_local_validates_host_strictly() {
        assert!(endpoint_is_local("http://127.0.0.1:8080/v1/chat/completions"));
        assert!(endpoint_is_local("http://localhost:11434/v1/chat/completions"));
        assert!(endpoint_is_local("http://[::1]:8000/v1"));
        assert!(!endpoint_is_local("https://127.0.0.1.attacker.com/v1"));
        assert!(!endpoint_is_local("https://localhost.evil.org/v1"));
        assert!(!endpoint_is_local("https://api.openai.com/v1/chat/completions"));
        assert!(!endpoint_is_local("not-a-url"));
    }

    #[test]
    fn deepl_selects_free_vs_pro_endpoint_and_parses_response() {
        assert_eq!(
            deepl_endpoint_for_key("abc123:fx"),
            "https://api-free.deepl.com/v2/translate"
        );
        assert_eq!(
            deepl_endpoint_for_key("abc123-pro-key"),
            "https://api.deepl.com/v2/translate"
        );

        let url = spawn_mock_http(
            200,
            r#"{"translations":[{"detected_source_language":"EN","text":"Привет"}]}"#,
        );
        let req = TranslationRequest {
            text: "Hello".into(),
            source_lang: "auto".into(),
            target_lang: "ru".into(),
            model_id: "deepl-api".into(),
        };
        let res = translate_deepl_with_endpoint(&req, "test:fx", &url).unwrap();
        assert_eq!(res.translated_text, "Привет");
        assert_eq!(res.detected_source_lang.as_deref(), Some("en"));
    }

    #[test]
    fn google_parses_response_and_never_leaks_api_key_in_errors() {
        let ok_url = spawn_mock_http(
            200,
            r#"{"data":{"translations":[{"translatedText":"Привет","detectedSourceLanguage":"en"}]}}"#,
        );
        let req = TranslationRequest {
            text: "Hello".into(),
            source_lang: "auto".into(),
            target_lang: "ru".into(),
            model_id: "google-api".into(),
        };
        let res = translate_google_with_endpoint(&req, "AIzaSySecretKey999", &ok_url).unwrap();
        assert_eq!(res.translated_text, "Привет");
        assert_eq!(res.detected_source_lang.as_deref(), Some("en"));

        let err_url = spawn_mock_http(401, r#"{"error":{"message":"bad key"}}"#);
        let err = translate_google_with_endpoint(&req, "AIzaSySecretKey999", &err_url).unwrap_err();
        assert!(
            !err.contains("AIzaSySecretKey999"),
            "API key leaked in error: {err}"
        );
    }

    #[test]
    fn yandex_parses_response() {
        let url = spawn_mock_http(
            200,
            r#"{"translations":[{"text":"Привет","detectedLanguageCode":"en"}]}"#,
        );
        let req = TranslationRequest {
            text: "Hello".into(),
            source_lang: "auto".into(),
            target_lang: "ru".into(),
            model_id: "yandex-api".into(),
        };
        let res = translate_yandex_with_endpoint(&req, "aqvn-secret", "b1gfolder", &url).unwrap();
        assert_eq!(res.translated_text, "Привет");
        assert_eq!(res.detected_source_lang.as_deref(), Some("en"));
    }

    #[test]
    fn openai_compatible_local_endpoint_parses_and_detects_auto_language() {
        let url = spawn_mock_http(
            200,
            r#"{"choices":[{"message":{"content":"Hello world"}}]}"#,
        );
        let mut config = AppConfig::default();
        config.api_provider_enabled = false; // Local loopback should work even with online APIs off.
        config.openai_model = "local-model".into();
        let req = TranslationRequest {
            text: "Привет мир".into(),
            source_lang: "auto".into(),
            target_lang: "en".into(),
            model_id: "custom-local".into(),
        };
        let res =
            translate_openai_compatible_with_endpoint(&config, &req, &url, None).unwrap();
        assert_eq!(res.translated_text, "Hello world");
        assert_eq!(res.detected_source_lang.as_deref(), Some("ru"));
    }

    #[test]
    fn hy_mt2_smoke_when_enabled() {
        if std::env::var("WAYLATE_HY_SMOKE").ok().as_deref() != Some("1") {
            return;
        }

        let paths = AppPaths::new().expect("app paths should resolve");
        let mut config = AppConfig::default();
        config.model_id = "tencent-hy-mt2-1.8b-gguf".into();
        let runtime = RuntimeManager::new();
        let request = TranslationRequest {
            text: "Hello world".into(),
            source_lang: "en".into(),
            target_lang: "ru".into(),
            model_id: "tencent-hy-mt2-1.8b-gguf".into(),
        };

        let response =
            translate_with_progress(&paths, &runtime, &config, &request, &mut |_| Ok(()))
                .expect("Hy-MT2 translation should succeed");
        assert!(!response.translated_text.trim().is_empty());
        eprintln!("Hy-MT2 translation: {}", response.translated_text);
        let _ = runtime.shutdown_all();
    }
}
