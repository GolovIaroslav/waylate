use crate::models;
use serde::{Deserialize, Serialize};
use whatlang::Lang;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DetectedLanguage {
    pub ui_code: String,
    pub model_code: String,
    pub label: String,
    pub confident: bool,
}

/// Detect the language of `text` and return `(ui_code, confident)`.
/// Returns `None` if the input is empty or contains no alphabetic characters.
pub fn detect_ui_code(text: &str) -> Option<(String, bool)> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let alpha_count = trimmed.chars().filter(|c| c.is_alphabetic()).count();
    if alpha_count == 0 {
        return None;
    }

    // Fast script-based check catches non-Latin scripts reliably even on 1-2 words.
    if let Some(script_lang) = detect_by_script(trimmed) {
        return Some((script_lang.to_string(), alpha_count >= 4));
    }

    // For short Latin inputs (< 24 alphabetic chars), diacritics beat trigram statistics
    // (e.g. single words like "ľudia", "řeč", "straße", "cześć").
    if alpha_count < 24 {
        if let Some(hint) = detect_latin_diacritic_hint(trimmed) {
            return Some((hint.to_string(), true));
        }
    }

    if let Some(info) = whatlang::detect(trimmed) {
        let code = map_whatlang(info.lang());
        if info.is_reliable() {
            return Some((code.to_string(), true));
        }
        // Check diacritic tie-breaker when whatlang has low confidence.
        if let Some(hint) = detect_latin_diacritic_hint(trimmed) {
            return Some((hint.to_string(), false));
        }
        // Short plain-ASCII strings (< 16 letters) frequently misclassify as Dutch/Afrikaans
        // in trigram models (e.g. "Hello world" -> nl with low confidence).
        if alpha_count < 16 && trimmed.is_ascii() {
            return Some(("en".to_string(), false));
        }
        return Some((code.to_string(), false));
    }

    if let Some(hint) = detect_latin_diacritic_hint(trimmed) {
        return Some((hint.to_string(), false));
    }

    // Pure basic Latin fallback for very short tokens like "hi" / "ok".
    if trimmed.chars().any(|c| c.is_ascii_alphabetic()) {
        return Some(("en".to_string(), false));
    }

    None
}

/// Convert a UI language code (e.g. `"en"`, `"ru"`) to the code expected by `model_id`
/// (e.g. `"eng_Latn"`, `"rus_Cyrl"` for NLLB-200 models).
pub fn ui_code_to_model_code(ui_code: &str, model_id: &str) -> String {
    if ui_code == "auto" {
        return "auto".to_string();
    }
    if model_id.starts_with("nllb-") {
        // If already a FLORES code, keep it.
        if ui_code.contains('_') {
            return ui_code.to_string();
        }
        let base = ui_code.split(['-', '_']).next().unwrap_or(ui_code);
        for lang in models::language_codes() {
            if lang.ui_code.eq_ignore_ascii_case(ui_code)
                || lang.ui_code.eq_ignore_ascii_case(base)
            {
                if let Some(nllb) = lang.nllb_code {
                    return nllb;
                }
            }
        }
        return "eng_Latn".to_string();
    }
    ui_code.to_string()
}

/// Convert a model-specific language code (such as NLLB's `"eng_Latn"`) back to the
/// short UI code (`"en"`). Passes through `"auto"` and already-short codes unchanged.
pub fn model_code_to_ui_code(code: &str) -> String {
    if code == "auto" || !code.contains('_') {
        return code.to_string();
    }
    for lang in models::language_codes() {
        if lang.nllb_code.as_deref() == Some(code) {
            return lang.ui_code;
        }
    }
    code.to_string()
}

/// Detect the language of `text` and resolve both UI and model-specific codes and display label.
pub fn detect_for_model(text: &str, model_id: &str) -> Option<DetectedLanguage> {
    let (ui_code, confident) = detect_ui_code(text)?;
    let model_code = ui_code_to_model_code(&ui_code, model_id);
    let label = language_label(&ui_code);
    Some(DetectedLanguage {
        ui_code,
        model_code,
        label,
        confident,
    })
}

pub fn language_label(ui_code: &str) -> String {
    models::language_codes()
        .into_iter()
        .find(|l| l.ui_code.eq_ignore_ascii_case(ui_code))
        .map(|l| l.label)
        .unwrap_or_else(|| ui_code.to_uppercase())
}

fn detect_by_script(text: &str) -> Option<&'static str> {
    let mut cyrillic = 0usize;
    let mut uk_markers = 0usize;
    let mut be_markers = 0usize;
    let mut sr_markers = 0usize;
    let mut mk_markers = 0usize;
    let mut cjk = 0usize;
    let mut kana = 0usize;
    let mut hangul = 0usize;
    let mut arabic = 0usize;
    let mut hebrew = 0usize;
    let mut greek = 0usize;
    let mut thai = 0usize;
    let mut devanagari = 0usize;
    let mut georgian = 0usize;
    let mut armenian = 0usize;

    for ch in text.chars() {
        match ch {
            '\u{0400}'..='\u{052F}' => {
                cyrillic += 1;
                match ch {
                    'і' | 'І' | 'ї' | 'Ї' | 'є' | 'Є' | 'ґ' | 'Ґ' => uk_markers += 1,
                    'ў' | 'Ў' => be_markers += 1,
                    'ђ' | 'Ђ' | 'љ' | 'Љ' | 'њ' | 'Њ' | 'ћ' | 'Ћ' | 'џ' | 'Џ' => {
                        sr_markers += 1
                    }
                    'ѓ' | 'Ѓ' | 'ќ' | 'Ќ' | 'ѕ' | 'Ѕ' => mk_markers += 1,
                    _ => {}
                }
            }
            '\u{3040}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' => kana += 1,
            '\u{AC00}'..='\u{D7AF}' | '\u{1100}'..='\u{11FF}' => hangul += 1,
            '\u{4E00}'..='\u{9FFF}' | '\u{3400}'..='\u{4DBF}' => cjk += 1,
            '\u{0600}'..='\u{06FF}' | '\u{0750}'..='\u{077F}' => arabic += 1,
            '\u{0590}'..='\u{05FF}' => hebrew += 1,
            '\u{0370}'..='\u{03FF}' => greek += 1,
            '\u{0E00}'..='\u{0E7F}' => thai += 1,
            '\u{0900}'..='\u{097F}' => devanagari += 1,
            '\u{10A0}'..='\u{10FF}' => georgian += 1,
            '\u{0530}'..='\u{058F}' => armenian += 1,
            _ => {}
        }
    }

    if kana > 0 {
        return Some("ja");
    }
    if hangul > 0 {
        return Some("ko");
    }
    if cjk > 0 {
        return Some("zh");
    }
    if cyrillic > 0 {
        if be_markers > 0 {
            return Some("be");
        }
        if uk_markers > 0 {
            return Some("uk");
        }
        if mk_markers > 0 {
            return Some("mk");
        }
        if sr_markers > 0 {
            return Some("sr");
        }
        // Let whatlang distinguish longer Bulgarian/Russian/etc. Cyrillic texts when it can.
        if text.chars().filter(|c| c.is_alphabetic()).count() >= 24 {
            if let Some(info) = whatlang::detect(text) {
                if info.is_reliable() {
                    let mapped = map_whatlang(info.lang());
                    if matches!(mapped, "ru" | "uk" | "bg" | "sr" | "be" | "mk" | "kk" | "ky") {
                        return Some(mapped);
                    }
                }
            }
        }
        return Some("ru");
    }
    if arabic > 0 {
        if let Some(info) = whatlang::detect(text) {
            if info.is_reliable() {
                let mapped = map_whatlang(info.lang());
                if matches!(mapped, "ar" | "fa" | "ur" | "ps" | "ug") {
                    return Some(mapped);
                }
            }
        }
        return Some("ar");
    }
    if hebrew > 0 {
        return Some("he");
    }
    if greek > 0 {
        return Some("el");
    }
    if thai > 0 {
        return Some("th");
    }
    if devanagari > 0 {
        return Some("hi");
    }
    if georgian > 0 {
        return Some("ka");
    }
    if armenian > 0 {
        return Some("hy");
    }

    None
}

fn detect_latin_diacritic_hint(text: &str) -> Option<&'static str> {
    for ch in text.chars() {
        match ch {
            'ľ' | 'Ľ' | 'ĺ' | 'Ĺ' | 'ŕ' | 'Ŕ' | 'ô' | 'Ô' | 'ä' | 'Ä' => {
                // Note: ä also occurs in German/Finnish/Estonian, so only treat Slovak-specific
                // chars immediately; check ä below only alongside Slovak letters or fallback.
                if matches!(ch, 'ľ' | 'Ľ' | 'ĺ' | 'Ĺ' | 'ŕ' | 'Ŕ' | 'ô' | 'Ô') {
                    return Some("sk");
                }
            }
            'ř' | 'Ř' | 'ě' | 'Ě' | 'ů' | 'Ů' => return Some("cs"),
            'ß' | 'ẞ' => return Some("de"),
            'ł' | 'Ł' | 'ą' | 'Ą' | 'ę' | 'Ę' | 'ś' | 'Ś' | 'ź' | 'Ź' | 'ż' | 'Ż' => {
                return Some("pl")
            }
            'ğ' | 'Ğ' | 'ı' | 'İ' | 'ş' | 'Ş' => return Some("tr"),
            'ñ' | 'Ñ' | '¿' | '¡' => return Some("es"),
            'ă' | 'Ă' | 'ș' | 'Ș' | 'ț' | 'Ț' => return Some("ro"),
            'ő' | 'Ő' | 'ű' | 'Ű' => return Some("hu"),
            _ => {}
        }
    }
    None
}

fn map_whatlang(lang: Lang) -> &'static str {
    match lang {
        Lang::Eng => "en",
        Lang::Rus => "ru",
        Lang::Slk => "sk",
        Lang::Ces => "cs",
        Lang::Ukr => "uk",
        Lang::Deu => "de",
        Lang::Fra => "fr",
        Lang::Spa => "es",
        Lang::Ita => "it",
        Lang::Por => "pt",
        Lang::Pol => "pl",
        Lang::Nld => "nl",
        Lang::Swe => "sv",
        Lang::Tur => "tr",
        Lang::Ara => "ar",
        Lang::Cmn => "zh",
        Lang::Jpn => "ja",
        Lang::Kor => "ko",
        Lang::Hin => "hi",
        Lang::Vie => "vi",
        Lang::Ind => "id",
        Lang::Ron => "ro",
        Lang::Hun => "hu",
        Lang::Fin => "fi",
        Lang::Dan => "da",
        Lang::Nob => "nb",
        Lang::Ell => "el",
        Lang::Heb => "he",
        Lang::Tha => "th",
        Lang::Bul => "bg",
        Lang::Hrv => "hr",
        Lang::Srp => "sr",
        Lang::Slv => "sl",
        Lang::Lit => "lt",
        Lang::Lav => "lv",
        Lang::Est => "et",
        Lang::Cat => "ca",
        Lang::Pes => "fa",
        Lang::Bel => "be",
        Lang::Kat => "ka",
        Lang::Hye => "hy",
        Lang::Aze => "az",
        Lang::Uzb => "uz",
        Lang::Urd => "ur",
        Lang::Ben => "bn",
        Lang::Tam => "ta",
        Lang::Tel => "te",
        Lang::Mar => "mr",
        Lang::Guj => "gu",
        Lang::Pan => "pa",
        Lang::Kan => "kn",
        Lang::Mal => "ml",
        Lang::Sin => "si",
        Lang::Nep => "ne",
        Lang::Mya => "my",
        Lang::Khm => "km",
        Lang::Afr => "af",
        Lang::Epo => "eo",
        Lang::Mkd => "mk",
        Lang::Amh => "am",
        Lang::Jav => "jv",
        Lang::Tgl => "tl",
        Lang::Tuk => "tk",
        Lang::Zul => "zu",
        Lang::Sna => "sn",
        Lang::Aka => "tw",
        Lang::Ori => "or",
        _ => "en",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_common_languages_including_short_inputs() {
        assert_eq!(detect_ui_code("Hello world").unwrap().0, "en");
        assert_eq!(detect_ui_code("Привет").unwrap().0, "ru");
        assert_eq!(detect_ui_code("Привіт, як справи?").unwrap().0, "uk");
        assert_eq!(detect_ui_code("Ahoj, ľudia ako sa máte?").unwrap().0, "sk");
        assert_eq!(detect_ui_code("Dobrý den, řeč je důležitá").unwrap().0, "cs");
        assert_eq!(
            detect_ui_code("Guten Morgen, wie geht es Ihnen heute?").unwrap().0,
            "de"
        );
        assert_eq!(
            detect_ui_code("Bonjour, comment allez-vous aujourd'hui ?").unwrap().0,
            "fr"
        );
        assert_eq!(detect_ui_code("你好世界").unwrap().0, "zh");
        assert_eq!(detect_ui_code("こんにちは世界").unwrap().0, "ja");
        assert_eq!(detect_ui_code("안녕하세요").unwrap().0, "ko");
    }

    #[test]
    fn returns_none_for_empty_or_symbols_only() {
        assert!(detect_ui_code("").is_none());
        assert!(detect_ui_code("   \n\t  ").is_none());
        assert!(detect_ui_code("123456 !@#").is_none());
    }

    #[test]
    fn maps_between_ui_and_nllb_flores_codes() {
        assert_eq!(
            ui_code_to_model_code("en", "nllb-200-distilled-600m-onnx"),
            "eng_Latn"
        );
        assert_eq!(
            ui_code_to_model_code("ru", "nllb-200-distilled-1.3b-onnx"),
            "rus_Cyrl"
        );
        assert_eq!(
            ui_code_to_model_code("sk", "nllb-200-distilled-600m-onnx"),
            "slk_Latn"
        );
        assert_eq!(
            ui_code_to_model_code("ru", "tencent-hy-mt2-1.8b-gguf"),
            "ru"
        );
        assert_eq!(model_code_to_ui_code("eng_Latn"), "en");
        assert_eq!(model_code_to_ui_code("rus_Cyrl"), "ru");
        assert_eq!(model_code_to_ui_code("auto"), "auto");
    }

    #[test]
    fn detect_for_model_returns_matching_model_code() {
        let detected = detect_for_model("Привет мир", "nllb-200-distilled-600m-onnx").unwrap();
        assert_eq!(detected.ui_code, "ru");
        assert_eq!(detected.model_code, "rus_Cyrl");
        assert_eq!(detected.label, "Russian");
    }
}
