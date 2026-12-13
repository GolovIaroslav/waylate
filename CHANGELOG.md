# Changelog

## 0.1.12 (2026-12-13)

- **Offline language detection:** added built-in `whatlang` + script/diacritic detection so **Auto detect** works across all local ONNX, GGUF, and OpenAI-compatible models, and updates live as you type or paste.
- **Instant auto-translate:** typing, pasting, or grabbing text via selection/clipboard automatically triggers translation (with `Ctrl+Enter` for immediate run).
- **UI & theme overhaul:** refreshed Light and Dark color palettes with semantic status badges, fixed sidebar rail overlap, eliminated Settings right-column clipping at `920×620` and `1040×720`, unified pane borders, and made language dropdowns mutually exclusive and right-aligned.
- **EN / RU / SK localization polish:** made UI language switching update all controls and language names immediately, fixed mixed-language labels, and fixed the window title.
- **Backend & API hardening:** added HTTP timeouts, automatic DeepL Free (`:fx`) vs Pro endpoint selection, stripped Google API keys from error messages, fixed strict loopback checks for custom endpoints, prevented catalog shadowing of downloadable GGUF models, and added mock-HTTP backend tests.
- **Public repo hygiene:** removed internal agent notes (`MEMORY.md`, `docs/github.md`) from git tracking and cleaned `PKGBUILD`.

## 0.1.11 (2026-12-09)

- Ask AI gets a **Provider** choice: OpenCode (default, free models such as `opencode/deepseek-v4.1-flash-free`), the official Antigravity CLI (`agy -p`, explanations only), or an OpenAI-compatible API key (Google AI Studio, OpenRouter, Ollama…).
- OpenCode runs inside a bubblewrap sandbox with a fresh empty home per request, so the agent cannot read your files; it still shares the host network.
- agy quota and login errors are shown once and never retried automatically.
- New `waylate translate-screenshot` command: select a screen region (Flameshot, Spectacle or grim + slurp), the AI provider reads its text, and Waylate opens it for translation.
- Existing configs keep using their API settings; new installs default to OpenCode.

## 0.1.10 (2026-10-27)

- Restore the previously local-only PDF selection normalization in the shipped app: remove artificial word-per-line and blank-line breaks from Wayland PRIMARY selection.
- Apply equivalent cleanup to clipboard fallback, explicit clipboard translation, and the tray command, including hyphenated words.
- Detect word-fragmented PDF clipboard content without merging regular paragraphs and short lists.
- Add regression coverage for PDF extraction, Cyrillic words, soft line wraps, hyphenation and paragraph preservation.
- Keep existing providers, API URLs, keys, AI settings, vocabulary, autostart and history unchanged.

## 0.1.9 (2026-10-27)

- Use the original source text for every AI explanation: no separate context checkbox.
- Place the optional AI question composer below the conversation, with send controls at the bottom.
- Remove redundant translator status/model cards from the bottom of the translation view; keep translation errors visible near the translate controls.
- Make the default system prompt concise and plain-text, automatically updating only the unchanged v0.1.8 default while preserving custom prompts.
- Explain the selected text when Ask AI is pressed with an empty question; follow-up questions are optional.
- Retain independent, bounded AI conversation threads per source text and language pair, including prior questions and answers.
- Keep AI conversation data in memory only, separate from translation history and saved vocabulary; all threads disappear when Waylate closes.
- Preserve the selected AI model, reasoning option, system prompt and ordinary translation workflow.

## 0.1.8 (2026-10-27)

- Add an opt-in AI question assistant separate from ordinary translation, dictionary lookups, and local vocabulary.
- Choose discovered models from `/models` or enter an ID manually; configure optional reasoning levels without forcing unsupported parameters.
- Separate returned reasoning from the final answer in a collapsible panel and identify truncated responses.
- Separate optional model listing from an explicit model-generation test request, so connection status reflects the requested operation.
- Configure one user-owned OpenAI-compatible connection: Base URL, optional system-keychain API key, model ID, optional /models discovery, and request timeout.
- Add an editable persistent system prompt with the target-language placeholder, a compact Ask AI panel, optional source-text context, and EN/RU/SK localization.
- Apply HTTPS-only remote URL validation, bounded non-streaming requests, safe HTTP/network errors, and protection against stale responses.
- Document AI usage, privacy, potential provider costs and API limitations, and an AnkiConnect follow-up design (not implemented).
- Preserve existing local history, dictionary, vocabulary, autostart, application ID, and saved configuration; AI remains off for existing installs unless explicitly enabled.

## 0.1.7 (2026-10-27)

- Add an opt-in, free online word dictionary showing multiple meanings, examples,
  per-sense translations and synonyms after translating a single word.
- Track whether a word has been looked up before, even when full translation
  history is disabled. Store saved vocabulary locally with removal and JSON,
  CSV and TSV exports.
- Localize dictionary settings, feedback and vocabulary in English, Russian and
  Slovak; show FreeDictionaryAPI and Wiktionary attribution.
- Let the main translation toolbar wrap under increased zoom instead of
  clipping language controls and buttons.
- Fix a double slash in the dictionary API path found during the manual live
  test; add a failing-then-passing URL regression test.
- Preserve existing configuration and autostart; dictionary is off by default.

## 0.1.6

- Replace the 16-language DeepL/Google/Yandex shortlist with DeepL's real ~30-language catalog and a much broader Google/Yandex list covering all major world regions, not just Europe/EN/RU.
- Fix DeepL translation to English or Portuguese, which required a regional target variant (EN-GB/EN-US, PT-PT/PT-BR) that the app never sent.
- Surface the detected source language in the UI when translating with `auto` source on a network provider.
- Fix autostart on login: use the running binary's absolute path in the `.desktop` entry instead of a bare `waylate` command, which failed under a minimal login PATH.

## 0.1.5

- Reposition Waylate as an API-key translator first (DeepL, Google, Yandex), with local models as an offline/privacy option, in the README and package metadata.
- Fix the popup window not raising above other windows when triggered from a background instance (e.g. a mouse macro) on KDE/Wayland; run under XWayland and activate via `xdotool` so KWin's focus-stealing prevention no longer blocks it.
- Add Vulkan GPU acceleration for AMD/Intel via a bundled llama-server Vulkan binary.
- Support fp16 KV-cache for the ONNX NLLB engine, shorten the model-cache lock, and initialize ONNX Runtime once instead of per translation.
- Fix local translation: block auto-detect for engines that need an explicit source language, use the correct TranslateGemma chat template, respect the configured context size, and fix the local llama-server URL constant.
- Harden config saves, secrets and history against corruption and bad input; add test coverage.
- Handle clipboard copy errors instead of failing silently, and fix a model reinstall race.
- Add a default-model picker to Settings, and a Save button for the Yandex Folder ID field.
- Fix the toolbar zoom controls overlapping the side rail, and a duplicate CSS rule that broke the API key rows' layout.

## 0.1.4

- Enable TranslateGemma: force the built-in gemma chat template so llama-server no longer crashes on the model's strict embedded template.
- Make online providers (DeepL, Google, Yandex) selectable as translation sources once their API key is saved and network access is on; group the model picker into local and online sections.
- Save API keys with an explicit Save button instead of auto-saving while typing; saving a network key now also turns network providers on. Keys are stored only in the system keychain.
- Add a button to unload models from memory, and collapse the translation footer (model status and acceleration banner) behind a toggle.
- Show recently used languages at the top of the language pickers.
- Auto-detect the source language for online providers (DeepL/Google) so you do not have to set it each time.
- Fix the translate button getting stuck disabled after a download or until switching tabs.
- GPU acceleration no longer closes the window without warning: it downloads, then asks you to restart, and shows an honest banner if the GPU runtime fails to load.

## 0.1.3

- Eliminate O(N²) KV-cache copies in the NLLB ONNX decoder: self-attention tensors are now moved directly between decoder steps instead of being extracted to Vec<f32> and re-uploaded on every token, cutting data-movement from ~10 GB to a constant per translation.
- Switch releases from tar.gz to AppImage — download once, mark executable, run.

## 0.1.2

- Add GitHub CI, Dependabot, issue templates, pull request template, contributing guide and security notes.
- Make the Waylate `W` button return to the translate view.
- Keep the closest compatible language when switching model profiles.

## 0.1.1

- Ignore non-text Wayland clipboard contents instead of pasting image bytes.
- Compact the translator popup: side rail navigation, smaller icons, icon-only clipboard actions.
- Prevent page-level scrolling in the main translator window.

## 0.1.0

- Added a Wayland-first popup translator workflow for KDE command shortcuts.
- Added local model profiles for OpenAI-compatible GGUF servers and NLLB/CTranslate2.
- Added disabled-by-default DeepL and Google API profiles.
- Added local config, optional SQLite history, tray menu and Arch packaging files.
