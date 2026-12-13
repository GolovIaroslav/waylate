<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import {
    CheckCircle2,
    ChevronDown,
    Clipboard,
    Copy,
    CircleHelp,
    Cpu,
    Download,
    FolderOpen,
    History,
    Languages,
    Power,
    RefreshCw,
    Repeat2,
    Save,
    Settings,
    Trash2,
    Zap,
    ZoomIn,
    ZoomOut,
  } from "@lucide/svelte";
  import { BookOpen, Bookmark, BookmarkCheck } from "@lucide/svelte";

  type ProviderKind =
    | "open-ai-compatible"
    | "deep-l"
    | "google"
    | "yandex"
    | "custom";

  type Language = {
    code: string;
    name: string;
  };

  type ModelProfile = {
    id: string;
    name: string;
    provider: ProviderKind;
    description: string;
    quantization: string;
    size: string;
    homepage: string;
    engineHint: string;
    defaultEndpoint?: string;
    hfRepo?: string;
    installCheckFiles?: string[];
    languages: Language[];
    downloadable: boolean;
  };

  type ModelInstallState = {
    modelId: string;
    status: "missing" | "partial" | "installed";
  };

  type EngineKind = "onnx-encoder-decoder" | "managed-llama-cpp" | "open-ai-compatible" | "network-api";
  type Audience = "beginner" | "high-quality" | "advanced";
  type PromptStyle = "chat" | "completion";

  type LanguageCode = {
    uiCode: string;
    label: string;
    nllbCode?: string;
    onnxMarianPair?: string;
    llmLanguageName?: string;
  };

  type TranslateModel = ModelProfile | ModelCatalogEntry;
  type UiLanguageOption = {
    code: string;
    name: string;
  };

  type ModelFile = {
    repo: string;
    path: string;
    sha256?: string;
    sizeBytes?: number;
    destination: string;
  };

  type ModelCatalogEntry = {
    id: string;
    name: string;
    engine: EngineKind;
    audience: Audience;
    license: string;
    licenseUrl: string;
    homepage: string;
    description: string;
    languages: LanguageCode[];
    actualLanguageCount?: number;
    files: ModelFile[];
    promptStyle?: PromptStyle;
    promptTemplate?: string;
    estimatedDownloadBytes: number;
    estimatedDiskBytes: number;
    minRamBytes?: number;
    downloadable: boolean;
  };

  type AppConfig = {
    modelId: string;
    sourceLang: string;
    targetLang: string;
    historyEnabled: boolean;
    dictionaryEnabled: boolean;
    autostart: boolean;
    localModelPolicy: string;
    localModelIdleTimeoutSecs: number;
    openaiEndpoint: string;
    openaiModel: string;
    assistantEnabled: boolean;
    assistantProvider: string;
    assistantName: string;
    assistantBaseUrl: string;
    assistantModel: string;
    assistantTimeoutSecs: number;
    assistantReasoningEffort: string;
    assistantSystemPrompt: string;
    customBackendMode: string;
    customModelPath: string;
    localLlamaServerPath: string;
    localPromptStyle: string;
    localPromptTemplate: string;
    localContextSize: number;
    apiProviderEnabled: boolean;
    yandexFolderId: string;
    uiLanguage: string;
    theme: string;
    gpuEnabled: boolean;
    vulkanGpuEnabled: boolean;
  };

  type HistoryEntry = {
    id: number;
    createdAt: string;
    sourceLang: string;
    targetLang: string;
    modelId: string;
    sourceText: string;
    translatedText: string;
  };

  type WordStatus = { seenCount: number; saved: boolean };
  type DictionaryMeaning = {
    partOfSpeech: string;
    definition: string;
    examples: string[];
    synonyms: string[];
    translations: string[];
  };
  type DictionaryResult = {
    word: string;
    language: string;
    pronunciations: string[];
    meanings: DictionaryMeaning[];
    sourceUrl?: string | null;
    previousLookups: number;
    saved: boolean;
  };
  type VocabularyItem = {
    word: string;
    language: string;
    translation: string;
    definition: string;
    example: string;
    seenCount: number;
    firstSeen: string;
    lastSeen: string;
  };

  type Snapshot = {
    config: AppConfig;
    catalog: ModelProfile[];
    installedModelIds: string[];
    modelStates: ModelInstallState[];
    history: HistoryEntry[];
    environment: {
      desktop: string;
      sessionType: string;
      hasWlClipboard: boolean;
      hasPython: boolean;
      hasNvidiaSmi: boolean;
      hasRocmSmi: boolean;
      hasLlamaServer: boolean;
      llamaCudaReported: boolean;
      totalMemoryBytes?: number;
    };
    runtime: {
      activeProfiles: {
        profileId: string;
        kind: string;
        device: string;
        idleSeconds: number;
      }[];
      selectedModelLoaded: boolean;
      selectedDevice?: string;
      onnxDevice?: string;
      llamaBinaryFound: boolean;
      llamaCudaReported: boolean;
      llamaVulkanReported: boolean;
      gpuVendor?: string;
      gpuName?: string;
    };
    hasDeeplKey: boolean;
    hasGoogleKey: boolean;
    hasYandexKey: boolean;
    hasLocalKey: boolean;
    hasAiKey: boolean;
    paths: {
      configDir: string;
      dataDir: string;
      modelsDir: string;
      historyDb: string;
      logsDir: string;
    };
  };

  type PendingRequest = {
    mode: "translate" | "settings";
    sourceText: string;
    notice?: string;
  };

  type DownloadProgress = {
    modelId: string;
    status: "starting" | "downloading" | "verifying" | "preparing" | "done" | "cancelled";
    message: string;
    progress: number;
    downloadedBytes: number;
    totalBytes?: number;
  };

  type TranslationProgress = {
    status: "streaming" | "done";
    translatedText: string;
  };

  type DetectedLanguage = {
    uiCode: string;
    modelCode: string;
    label: string;
    confident: boolean;
  };

  type UiLang = "en" | "ru" | "sk";

  let snapshot: Snapshot | null = null;
  let config: AppConfig | null = null;
  let tab: "translate" | "settings" | "history" | "vocabulary" = "translate";
  let sourceText = "";
  let translatedText = "";
  let detectedSourceLang: string | null = null;
  let status = "";
  let error = "";
  let translating = false;
  let testing = false;
  let downloading = false;
  let deeplKey = "";
  let googleKey = "";
  let yandexKey = "";
  let localKey = "";
  let probeResult = "";
  let uiScale = 1;
  let sourceLanguageQuery = "";
  let targetLanguageQuery = "";
  let sourceLanguageOpen = false;
  let targetLanguageOpen = false;
  let downloadState: DownloadProgress | null = null;
  let activeHelp: keyof typeof helpTexts | null = null;
  let helpCloseTimer: number | undefined;
  let translateTimer: number | undefined;
  let detectTimer: number | undefined;
  let translateSeq = 0;
  let detectSeq = 0;
  let uiLang: UiLang = "en";
  let configSaveTimer: number | undefined;
  let configSignature = "";
  let configSaveBusy = false;
  let configSaveQueued = false;
  let modelProfiles: ModelCatalogEntry[] = [];
  let modelStatuses: Record<string, string> = {};
  let runtimeLogName = "llama-server.log";
  let runtimeLogText = "";
  let runtimeLogLoading = false;
  let showAccelInfo = false;
  let gpuBusy = false;
  let gpuProgress = 0;
  let gpuMessage = "";
  let gpuError = "";
  let gpuReadyRestart = false;
  let footerCollapsed = false;
  let recentLangs: string[] = [];
  let unloadingModels = false;
  let dictionaryResult: DictionaryResult | null = null;
  let dictionaryLoading = false;
  let dictionaryError = "";
  let wordStatus: WordStatus | null = null;
  let vocabulary: VocabularyItem[] = [];
  let vocabularyError = "";
  let exportPath = "";
  let checkedWordKey = "";
  let dictionaryLookupRequest = 0;
  let dictionaryTranslatedKey = "";
  type AiTurn = {
    question: string;
    prompt: string;
    answer: string;
    reasoning: string | null;
    truncated: boolean;
  };
  const AI_EXPLANATION = "Briefly explain the source text's meaning and usage. Include an example only if useful.";
  let aiQuestion = "";
  let aiChats: Record<string, AiTurn[]> = {};
  let aiPending: Record<string, boolean> = {};
  let aiChatErrors: Record<string, string> = {};
  let aiContextKey = "";
  let aiPreviousContextKey = "";
  let visibleAiTurns: AiTurn[] = [];
  let aiManualModelEntry = true;
  let aiModels: string[] = [];
  let aiKey = "";
  let aiTestStatus = "";
  let aiModelLoading = false;


  type SecretProvider = "deepl" | "google" | "yandex" | "openai-compatible" | "ai-assistant";

  $: selectedModel = modelProfiles.find((model) => model.id === config?.modelId)
    ?? snapshot?.catalog.find((model) => model.id === config?.modelId);
  $: languages = normalizedLanguages(selectedModel);
  $: localModelReady = Boolean(selectedModel && (specModelState(selectedModel.id) === "installed" || isModelInstalled(selectedModel.id) || hasInstalledModelFiles()));
  $: curatedModels = modelProfiles;
  $: selectableModels = availableTranslateModels(snapshot, config);
  $: networkProviderIds = new Set(["deepl-api", "google-api", "yandex-api"]);
  $: localSelectableModels = selectableModels.filter((m) => !networkProviderIds.has(m.id));
  $: networkSelectableModels = selectableModels.filter((m) => networkProviderIds.has(m.id));
  $: canTranslateNow = !translating && !testing && selectableModels.length > 0;
  $: if (config && selectableModels.length && !selectableModels.find((m) => m.id === config?.modelId)) {
    changeModel(selectableModels[0].id);
  }
  $: uiLang = (config?.uiLanguage === "ru" || config?.uiLanguage === "sk" ? config.uiLanguage : "en") as UiLang;
  $: t = (key: keyof typeof uiTexts.en) => uiTexts[uiLang][key];
  $: help = (key: keyof typeof helpTexts) => helpTexts[key][uiLang];
  $: languageLabel = (code: string) => displayLanguageName(code, languages, uiLang);
  $: recentSourceLanguages = recentLanguageOptions(languages, recentLangs, true);
  $: recentTargetLanguages = recentLanguageOptions(languages, recentLangs, false);
  $: sourceFilterResult = filteredLanguages(languages, sourceLanguageQuery, true, uiLang);
  $: targetFilterResult = filteredLanguages(languages, targetLanguageQuery, false, uiLang);
  $: aiContextKey = JSON.stringify([
    sourceText.trim(),
    config?.sourceLang ?? "",
    config?.targetLang ?? "",
    config?.assistantBaseUrl ?? "",
    config?.assistantModel ?? "",
  ]);
  $: visibleAiTurns = aiChats[aiContextKey] ?? [];
  $: if (aiContextKey !== aiPreviousContextKey) {
    aiPreviousContextKey = aiContextKey;
    aiQuestion = "";
  }
  // Decide which acceleration banner to show on the translate view:
  //   "gpu"        — local translation is actually running on a GPU (success pill)
  //   "cpu-upsell" — running on CPU but NVIDIA GPU exists → offer CUDA speed-up
  //   "cpu-vulkan" — running on CPU with AMD/Intel GPU → offer Vulkan speed-up
  //   null         — nothing actionable (no model loaded yet, or no usable GPU)
  $: accelMode = computeAccelMode(snapshot, config);
  $: if (config) applyTheme(config.theme);
  $: if (config && snapshot) scheduleConfigSave();
  $: singleWord = config?.dictionaryEnabled ? getSingleWord(sourceText) : null;
  $: wordKey = singleWord && config?.dictionaryEnabled ? `${singleWord.toLocaleLowerCase()}|${config.sourceLang}|${config.targetLang}|${config.modelId}` : "";
  $: translationWordKey = wordKey;
  $: if (checkedWordKey !== wordKey) {
    checkedWordKey = wordKey;
    wordStatus = null;
    dictionaryResult = null;
    dictionaryError = "";
    dictionaryLoading = false;
    dictionaryLookupRequest++;
    if (wordKey && singleWord && config) void checkWordStatus(singleWord, config.sourceLang, wordKey);
  }
  $: if (config && !config.dictionaryEnabled && tab === "vocabulary") tab = "settings";

  const languageAliases: Record<string, string[]> = {
    auto: ["auto"],
    en: ["en", "eng_Latn"],
    eng_Latn: ["eng_Latn", "en"],
    ru: ["ru", "rus_Cyrl"],
    rus_Cyrl: ["rus_Cyrl", "ru"],
    sk: ["sk", "slk_Latn"],
    slk_Latn: ["slk_Latn", "sk"],
    cs: ["cs", "ces_Latn"],
    ces_Latn: ["ces_Latn", "cs"],
    de: ["de", "deu_Latn"],
    deu_Latn: ["deu_Latn", "de"],
    uk: ["uk", "ukr_Cyrl"],
    ukr_Cyrl: ["ukr_Cyrl", "uk"],
    pl: ["pl", "pol_Latn"],
    pol_Latn: ["pol_Latn", "pl"],
    fr: ["fr", "fra_Latn"],
    fra_Latn: ["fra_Latn", "fr"],
    es: ["es", "spa_Latn"],
    spa_Latn: ["spa_Latn", "es"],
    zh: ["zh", "zho_Hans"],
    zho_Hans: ["zho_Hans", "zh"],
    ja: ["ja", "jpn_Jpan"],
    jpn_Jpan: ["jpn_Jpan", "ja"],
    it: ["it", "ita_Latn"],
    ita_Latn: ["ita_Latn", "it"],
    pt: ["pt", "por_Latn"],
    por_Latn: ["por_Latn", "pt"],
    tr: ["tr", "tur_Latn"],
    tur_Latn: ["tur_Latn", "tr"],
    ko: ["ko", "kor_Hang"],
    kor_Hang: ["kor_Hang", "ko"],
  };

  const languageSearchAliases: Record<string, string[]> = {
    auto: ["auto", "detect", "авто", "автоопределение", "определить", "automaticky", "rozpoznať"],
    en: ["english", "английский", "англ", "anglictina", "angličtina"],
    eng_Latn: ["english", "английский", "англ", "anglictina", "angličtina"],
    ru: ["russian", "русский", "рус", "rustina", "ruština"],
    rus_Cyrl: ["russian", "русский", "рус", "rustina", "ruština"],
    sk: ["slovak", "словацкий", "slovencina", "slovenčina"],
    slk_Latn: ["slovak", "словацкий", "slovencina", "slovenčina"],
    cs: ["czech", "чешский", "cestina", "čeština"],
    ces_Latn: ["czech", "чешский", "cestina", "čeština"],
    de: ["german", "немецкий", "nemcina", "nemčina"],
    deu_Latn: ["german", "немецкий", "nemcina", "nemčina"],
    uk: ["ukrainian", "украинский", "ukrajincina", "ukrajinčina"],
    ukr_Cyrl: ["ukrainian", "украинский", "ukrajincina", "ukrajinčina"],
    pl: ["polish", "польский", "polstina", "poľština"],
    pol_Latn: ["polish", "польский", "polstina", "poľština"],
    fr: ["french", "французский", "francuzstina", "francúzština"],
    fra_Latn: ["french", "французский", "francuzstina", "francúzština"],
    es: ["spanish", "испанский", "spanielcina", "španielčina"],
    spa_Latn: ["spanish", "испанский", "spanielcina", "španielčina"],
    zh: ["chinese", "китайский", "cinstina", "čínština"],
    zho_Hans: ["chinese", "китайский", "cinstina", "čínština"],
    ja: ["japanese", "японский", "japoncina", "japončina"],
    jpn_Jpan: ["japanese", "японский", "japoncina", "japončina"],
    it: ["italian", "итальянский", "taliancina", "taliančina"],
    ita_Latn: ["italian", "итальянский", "taliancina", "taliančina"],
    pt: ["portuguese", "португальский", "portugalcina", "portugalčina"],
    por_Latn: ["portuguese", "португальский", "portugalcina", "portugalčina"],
    tr: ["turkish", "турецкий", "turectina", "turečtina"],
    tur_Latn: ["turkish", "турецкий", "turectina", "turečtina"],
    ko: ["korean", "корейский", "korejcina", "kórejčina"],
    kor_Hang: ["korean", "корейский", "korejcina", "kórejčina"],
  };

  const helpTexts = {
    openaiEndpoint: {
      en: "For custom setups only.",
      ru: "Только для своей ручной настройки.",
      sk: "Len pre vlastné ručné nastavenie.",
    },
    openaiModel: {
      en: "Name used by a custom local setup.",
      ru: "Имя модели для ручной настройки.",
      sk: "Názov modelu pre ručné nastavenie.",
    },
    localModelPolicy: {
      en: "Balanced keeps the model warm for a while, Fast preloads it, Memory saver unloads it after each translation.",
      ru: "Стандартно держит модель в памяти ещё некоторое время. Быстрый старт загружает её заранее. Экономия памяти выгружает модель после каждого перевода.",
      sk: "Balanced nechá model chvíľu nahratý, Fast ho prednačíta, Memory saver ho po každom preklade uvoľní.",
    },
    localModelIdleTimeout: {
      en: "How long the warm local runtime stays loaded after the last translation in Balanced mode.",
      ru: "Как долго модель остаётся в памяти после последнего перевода в стандартном режиме.",
      sk: "Ako dlho zostane lokálny runtime po poslednom preklade nahratý v režime Balanced.",
    },
    customBackendMode: {
      en: "External OpenAI-compatible uses your own server. Managed GGUF starts a hidden llama-server process for a local GGUF file.",
      ru: "Внешний OpenAI-совместимый сервер подключается к уже запущенному серверу. Встроенный GGUF сам запускает локальный llama-server для файла GGUF.",
      sk: "Externý OpenAI-kompatibilný server používa váš vlastný server. Spravovaný GGUF sám spustí lokálny llama-server pre GGUF súbor.",
    },
    customModelPath: {
      en: "Path to a local GGUF file when Managed GGUF mode is selected.",
      ru: "Путь к локальному GGUF-файлу в режиме встроенного GGUF.",
      sk: "Cesta k lokálnemu GGUF súboru v režime spravovaného GGUF.",
    },
    localLlamaServerPath: {
      en: "Optional path to a custom llama-server binary. Leave empty to use `llama-server` from PATH.",
      ru: "Необязательный путь к своему исполняемому файлу llama-server. Если пусто, используется llama-server из PATH.",
      sk: "Voliteľná cesta k vlastnému llama-server. Ak je prázdne, použije sa llama-server z PATH.",
    },
    localPromptStyle: {
      en: "Chat fits instruct models. Completion fits raw text continuation models.",
      ru: "Режим диалога подходит для instruct-моделей. Режим дополнения — для моделей продолжения текста.",
      sk: "Štýl chatu je pre instruct modely. Štýl dopĺňania pre modely pokračovania textu.",
    },
    localPromptTemplate: {
      en: "Available placeholders: {source}, {target}, {text}.",
      ru: "Доступные подстановки: {source}, {target}, {text}.",
      sk: "Dostupné zástupné symboly: {source}, {target}, {text}.",
    },
    localContextSize: {
      en: "Context window passed to llama-server for managed GGUF mode.",
      ru: "Размер контекста, передаваемый в llama-server в режиме встроенного GGUF.",
      sk: "Veľkosť kontextu odovzdaná do llama-servera v režime spravovaného GGUF.",
    },
    history: {
      en: "When enabled, translations are stored locally in SQLite. Nothing is uploaded because of history.",
      ru: "Если включено, переводы сохраняются локально в SQLite. История никуда не отправляется.",
      sk: "Ak je zapnuté, preklady sa ukladajú lokálne do SQLite. História nič neodosiela do siete.",
    },
    dictionary: {
      en: "Off by default. For a single word, fetches definitions, examples and translations from FreeDictionaryAPI (Wiktionary). Only the selected word goes online; saved words stay on this computer, separately from translation history.",
      ru: "По умолчанию выключено. Для одного слова загружает определения, примеры и варианты перевода из FreeDictionaryAPI (Wiktionary). В сеть уходит только выбранное слово; сохранённые слова остаются на компьютере отдельно от истории переводов.",
      sk: "Predvolene vypnuté. Pri jednom slove načíta definície, príklady a preklady z FreeDictionaryAPI (Wiktionary). Online sa posiela iba vybrané slovo; uložené slová zostanú lokálne oddelene od histórie prekladov.",
    },
    autostart: {
      en: "Starts Waylate in the background so the tray and shortcut workflow are ready after login.",
      ru: "Запускает Waylate в фоне, чтобы значок в трее и горячие клавиши были готовы после входа в систему.",
      sk: "Spustí Waylate na pozadí, aby bol tray a workflow so skratkou pripravený po prihlásení.",
    },
    networkApis: {
      en: "Allows cloud providers. Keep this off if you only want local translation.",
      ru: "Разрешает облачные провайдеры. Оставьте выключенным для работы только с локальным переводом.",
      sk: "Povolí cloudových poskytovateľov. Nechajte vypnuté, ak chcete iba lokálny preklad.",
    },
    deeplKey: {
      en: "DeepL Free/Pro API key. Text is sent to DeepL only when the DeepL profile is selected and network providers are enabled.",
      ru: "API-ключ DeepL Free/Pro. Текст отправляется в DeepL только когда выбран профиль DeepL и включены сетевые провайдеры.",
      sk: "API kľúč DeepL Free/Pro. Text sa odošle do DeepL iba keď je vybraný DeepL profil a sieťoví poskytovatelia sú povolení.",
    },
    googleKey: {
      en: "Google Cloud Translation API key. The user owns the Cloud project and quota.",
      ru: "API-ключ Google Cloud Translation для собственного проекта и квоты.",
      sk: "API kľúč Google Cloud Translation pre vlastný projekt a kvótu.",
    },
    yandexKey: {
      en: "Yandex Cloud Translate API key. You also need a Folder ID below.",
      ru: "API-ключ Yandex Cloud Translate. Также потребуется идентификатор каталога ниже.",
      sk: "API kľúč Yandex Cloud Translate. Nižšie treba zadať aj ID priečinka.",
    },
    yandexFolderId: {
      en: "ID of your Yandex Cloud folder.",
      ru: "Идентификатор каталога в Yandex Cloud.",
      sk: "ID priečinka v Yandex Cloud.",
    },
    localBearer: {
      en: "Only needed for a custom local setup.",
      ru: "Нужно только при авторизации на своём сервере.",
      sk: "Potrebné iba pre vlastný lokálny server s autorizáciou.",
    },
    uiLanguage: {
      en: "Changes the visible interface language immediately and saves it automatically.",
      ru: "Меняет язык интерфейса сразу. Изменение сохраняется автоматически.",
      sk: "Okamžite zmení jazyk rozhrania a automaticky ho uloží.",
    },
    theme: {
      en: "Switches the interface between light and dark mode and saves it automatically.",
      ru: "Переключает интерфейс между светлой и тёмной темой. Изменение сохраняется автоматически.",
      sk: "Prepína rozhranie medzi svetlým a tmavým režimom a zmenu automaticky uloží.",
    },
  } as const;

  const uiTexts = {
    en: {
      translate: "Translate",
      aiTitle: "Ask AI",
      aiEnabled: "Enable AI assistant",
      aiProvider: "Connection name",
      aiBaseUrl: "Base URL",
      aiModel: "Model ID",
      aiChooseModel: "Available models",
      aiManualModel: "Enter model ID manually",
      aiReasoningEffort: "Reasoning effort",
      aiReasoningDefault: "Provider default",
      aiReasoningNone: "Off (if supported)",
      aiReasoningMinimal: "Minimal",
      aiReasoningLow: "Low",
      aiReasoningMedium: "Medium",
      aiReasoningHigh: "High",
      aiReasoningXhigh: "Extra high",
      aiReasoningHint: "Not all models support these levels. Unsupported values can return an API error.",
      aiReasoningDetails: "Model reasoning (if returned)",
      aiAnswerTruncated: "The model stopped at its output limit; the answer may be incomplete.",
      aiTimeout: "Timeout (seconds)",
      aiKey: "Optional API key",
      aiSaveKey: "Save key",
      aiClearKey: "Remove key",
      aiFindModels: "Fetch models",
      aiTestModel: "Test model",
      aiConnectionOk: "Model responded successfully.",
      aiModelsFound: "{count} models available",
      aiNoModels: "No models returned — enter an ID manually",
      aiPrompt: "System prompt ({target_language} inserts the answer language)",
      aiResetPrompt: "Reset prompt",
      aiQuestion: "Question or follow-up (optional)",
      aiQuestionHint: "Ask a question or leave empty for an explanation",
      aiContextHint: "Source text is always included.",
      aiExplain: "Explain text",
      aiAutoExplain: "Explanation",
      aiSend: "Ask",
      aiSending: "Asking...",
      aiAnswer: "AI answer",
      aiNotice: "Remote AI services may charge per request and receive the submitted text.",
      aiBackend: "Provider",
      aiBackendOpencode: "OpenCode (free models)",
      aiBackendAgy: "Antigravity CLI (agy)",
      aiBackendApi: "API key (Google AI Studio, OpenRouter, Ollama…)",
      aiOpencodeHint: "Runs the official OpenCode CLI in a sandbox: it cannot see your files, but it can use the network, including local services on this computer. Free models are rate-limited, and the text or screenshot is sent to the model provider. Needs opencode and bubblewrap installed.",
      aiAgyHint: "Runs the official Antigravity CLI (agy -p) with your Google account. Use it only for occasional questions: frequent automated calls can get the account limited. Screenshots are never sent to agy.",
      aiApiHint: "Any OpenAI-compatible API. For Google AI Studio use https://generativelanguage.googleapis.com/v1beta/openai and your API key.",
      aiScreenshotHint: "Screenshot translation: bind a shortcut to the command  waylate translate-screenshot",

      settings: "Settings",
      history: "History",
      model: "Model",
      from: "From",
      to: "To",
      autoDetect: "Auto detect",
      viewsLabel: "Views",
      translationOptionsLabel: "Translation options",
      zoomLabel: "Interface zoom",
      zoomOut: "Zoom out",
      zoomReset: "Reset zoom",
      zoomIn: "Zoom in",
      moreLanguagesHint: "Type to search all {count} languages…",
      swapLanguages: "Swap languages",
      searchLanguage: "Search language",
      source: "Text",
      translation: "Translation",
      sourcePlaceholder: "Type or paste text to translate",
      translationPlaceholder: "Translation",
      readSelection: "Use selected text",
      pasteClipboard: "Paste from clipboard",
      copyTranslation: "Copy translation",
      defaultModel: "Default model",
      defaultModelHint: "Loads automatically when Waylate starts. Pick an API provider (DeepL, Google, Yandex) to skip loading a local neural network and save RAM.",
      localModel: "Local model",
      runtimeLoaded: "Loaded",
      runtimeCold: "Not loaded yet",
      loadingModel: "Loading model...",
      ready: "Ready",
      comingSoon: "Coming soon",
      download: "Download",
      downloading: "Downloading",
      startingDownload: "Starting download",
      verifyingDownload: "Verifying",
      cancel: "Cancel",
      retry: "Retry",
      device: "Device",
      onnxDeviceLabel: "ONNX device",
      ggufDeviceLabel: "GGUF device",
      graphicsCardLabel: "Graphics card",
      modelNotLoadedYet: "Model not loaded yet",
      modelMemory: "Model memory",
      balanced: "Balanced",
      fast: "Fast",
      memorySaver: "Memory saver",
      idleTimeout: "Idle timeout",
      minutesShort: "min",
      advancedLocalBackend: "Advanced",
      customLocalHint: "Start any local OpenAI-compatible server (Ollama, llama-server, LM Studio, etc.) and enter its address below. Example: ollama serve → http://localhost:11434/v1/chat/completions",
      customBackendMode: "Custom mode",
      externalOpenAi: "External OpenAI-compatible",
      managedGguf: "Managed GGUF",
      openaiEndpoint: "Custom endpoint",
      modelName: "Model name",
      placeholderLocalModel: "local-translation-model",
      placeholderFolderId: "Folder ID",
      customModelPath: "GGUF model path",
      llamaServerPath: "llama-server path",
      promptStyle: "Prompt style",
      promptTemplate: "Prompt template",
      contextSize: "Context size",
      chatStyle: "Chat",
      completionStyle: "Completion",
      privacyApis: "Privacy and APIs",
      interfaceLanguage: "Interface language",
      theme: "Theme",
      light: "Light",
      dark: "Dark",
      saveHistory: "Save translation history locally",
      enableDictionary: "Enable word dictionary (online lookups)",
      vocabulary: "My vocabulary",
      wordDetails: "Word meanings",
      wordFirst: "Not looked up before",
      wordSeen: "Dictionary lookups: {count}",
      saveWord: "Add to vocabulary",
      removeSavedWord: "Remove saved word",
      dictionaryLoading: "Looking up meanings…",
      dictionaryUnavailable: "Dictionary unavailable",
      dictionaryEmpty: "No meanings found for this word.",
      wordSavingError: "Could not save word",
      wordTranslations: "Other translations",
      wordSynonyms: "Synonyms",
      dictionaryOnlineNote: "Source",
      vocabEmpty: "No saved words yet. Translate one word and add it here.",
      vocabExport: "Export vocabulary",
      vocabExported: "Exported to",
      autostart: "Start Waylate in background",
      networkApis: "Allow network API providers",
      apiKeysNote: "DeepL, Google and Yandex need your own key.",
      apiKeysActivationNote: "Save a key and turn on network access below to add that provider to the Model picker.",
      localModelsGroup: "Local models",
      onlineProvidersGroup: "Online (API key)",
      deeplKey: "DeepL API key",
      googleKey: "Google API key",
      yandexKey: "Yandex API key",
      yandexFolderId: "Yandex Folder ID",
      localBearer: "Local bearer token",
      storedSecret: "Enter a new key",
      optionalLocalServer: "Optional",
      localHistory: "Local history",
      clear: "Clear",
      historyDisabled: "History is disabled. Enable it in Settings if you want local SQLite history.",
      noHistory: "No saved translations yet.",
      loading: "Loading Waylate...",
      nothingToTranslate: "Nothing to translate.",
      translationCopied: "Translation copied.",
      clipboardError: "Could not copy. Is wl-clipboard installed?",
      settingsSaved: "Settings saved.",
      keySaved: "API key saved.",
      keyRemoved: "API key removed.",
      backendOk: "Translation works.",
      translationReady: "Translation is ready.",
      downloaded: "Ready",
      localRuntimeUnavailable: "The local translator did not respond. Waylate restarted it. Please try again.",
      size: "Size",
      languages: "Languages",
      diagnostics: "Diagnostics",
      noModelsInstalled: "No translation model is ready yet. Download one in Settings.",
      localModelReadyHint: "This model is ready to translate.",
      localModelMissingHint: "This model is not installed - Download it in Settings.",
      modelInstalledCold: "The model is installed. It will load into memory on the first translation.",
      modelInstalledWarm: "The model is installed and already loaded into memory.",
      modelNeedsDownload: "The model is not installed yet. Download it below.",
      modelNeedsRetry: "The previous download did not finish. Download the model again.",
      builtInModels: "Built-in models",
      runtimeProbe: "Check local translation",
      modelDetails: "Details",
      savedInSystem: "Saved in the system",
      enterNewKey: "Enter a new key",
      clearField: "Clear field",
      deleteKey: "Remove saved key",
      deleteEntry: "Delete entry",
      partialDownload: "Download again",
      reinstall: "Reinstall",
      deleteModel: "Delete",
      openModelFolder: "Open models folder",
      openConfigFolder: "Open settings folder",
      openLogsFolder: "Open logs folder",
      sampleTranslation: "Sample translation",
      recentLog: "Recent runtime log",
      noRuntimeLog: "No log output yet.",
      modelRamWarning: "This model may be too heavy for this PC.",
      accelOnGpu: "Translating on your graphics card — nice and fast.",
      accelOnCpuTitle: "Translating on your processor",
      accelOnCpuBody: "It works fine, just a little slower.",
      accelOnCpuBodyGpu: "Detected {gpu} — translation can run faster on it.",
      accelLearnMore: "Tell me more",
      accelClose: "Got it",
      accelInfoTitle: "Making translation faster",
      accelInfoBody: "Right now translation uses your processor. That is reliable and works on every computer — just a bit slower.",
      accelInfoBodyGpu: "Your computer has a graphics card ({gpu}). Graphics cards can translate much faster.",
      accelInfoSoon: "A one-click \"Speed it up\" button is on the way in a future update. It will download and switch everything on for you automatically. For now you do not need to do anything — translation keeps working.",
      accelInfoSize: "This is a one-time download of about 4 GB (the graphics runtime plus a faster model). Make sure you are on Wi-Fi. The app will restart by itself when it is ready.",
      accelVulkanInfoSize: "Downloads ~31 MB Vulkan runtime. If you don't have a GGUF model yet, it also downloads Hy-MT2 1.8B (~1.1 GB). No restart needed.",
      accelVulkanWorking: "Setting up Vulkan on your graphics card…",
      accelInfoAction: "Speed it up",
      accelCancel: "Maybe later",
      accelWorking: "Setting up your graphics card…",
      accelNoCancel: "This download can't be cancelled — please let it finish.",
      accelErrorTitle: "Could not turn it on",
      accelRetry: "Try again",
      accelDisable: "Switch back to processor",
      accelStalledTitle: "GPU is on, but translation is still using the processor",
      accelStalledBody: "The graphics runtime could not load, so Waylate fell back to the processor.",
      runningSummaryCpu: "Currently running on: processor",
      runningSummaryGpu: "Currently running on: {gpu}",
      accelReadyRestart: "Graphics acceleration is ready. Restart Waylate to switch to the GPU.",
      accelRestartNow: "Restart now",
      keySave: "Save",
      modelsUnloaded: "Models unloaded from memory.",
      unloadModel: "Unload model from memory",
      recentLanguages: "Recently used",
      apiKeysStorageNote: "Keys are stored only in your system keychain on this computer — never in the app files or online.",
      footerToggle: "Show/hide details",
    },
    ru: {
      translate: "Перевести",
      aiTitle: "Спросить ИИ",
      aiEnabled: "Включить ИИ-помощника",
      aiProvider: "Имя подключения",
      aiBaseUrl: "Адрес API (Base URL)",
      aiModel: "ID модели",
      aiChooseModel: "Доступные модели",
      aiManualModel: "Ввести ID модели вручную",
      aiReasoningEffort: "Уровень рассуждений",
      aiReasoningDefault: "По умолчанию у провайдера",
      aiReasoningNone: "Выключить (если поддерживается)",
      aiReasoningMinimal: "Минимальный",
      aiReasoningLow: "Низкий",
      aiReasoningMedium: "Средний",
      aiReasoningHigh: "Высокий",
      aiReasoningXhigh: "Очень высокий",
      aiReasoningHint: "Не все модели поддерживают уровни. Несовместимая настройка может вызвать ошибку API.",
      aiReasoningDetails: "Рассуждения модели (если доступны)",
      aiAnswerTruncated: "Модель достигла лимита вывода; ответ может быть неполным.",
      aiTimeout: "Таймаут (секунды)",
      aiKey: "API-ключ (необязательно)",
      aiSaveKey: "Сохранить ключ",
      aiClearKey: "Удалить ключ",
      aiFindModels: "Получить модели",
      aiTestModel: "Проверить модель",
      aiConnectionOk: "Модель успешно ответила.",
      aiModelsFound: "Доступно моделей: {count}",
      aiNoModels: "Список пуст — введите ID вручную",
      aiPrompt: "Системный промпт ({target_language} — язык ответа)",
      aiResetPrompt: "Сбросить промпт",
      aiQuestion: "Вопрос или уточнение (необязательно)",
      aiQuestionHint: "Напишите вопрос или оставьте пустым для объяснения текста",
      aiContextHint: "Исходный текст всегда учитывается.",
      aiExplain: "Объяснить текст",
      aiAutoExplain: "Объяснение",
      aiSend: "Спросить",
      aiSending: "Ожидание...",
      aiAnswer: "Ответ ИИ",
      aiNotice: "Облачные сервисы могут тарифицировать запросы и получать отправленный текст.",
      aiBackend: "Провайдер",
      aiBackendOpencode: "OpenCode (бесплатные модели)",
      aiBackendAgy: "Antigravity CLI (agy)",
      aiBackendApi: "API-ключ (Google AI Studio, OpenRouter, Ollama…)",
      aiOpencodeHint: "Запускает официальный OpenCode CLI в песочнице: он не видит файлы на диске, но имеет доступ к сети, включая локальные сервисы на этом компьютере. У бесплатных моделей есть лимиты, а текст или скриншот отправляется провайдеру. Нужны установленные opencode и bubblewrap.",
      aiAgyHint: "Запускает официальный Antigravity CLI (agy -p) через Google-аккаунт. Подходит только для редких вопросов: частые автоматические вызовы могут привести к ограничению аккаунта. Скриншоты в agy не отправляются.",
      aiApiHint: "Любой OpenAI-совместимый API. Для Google AI Studio укажите https://generativelanguage.googleapis.com/v1beta/openai и API-ключ.",
      aiScreenshotHint: "Перевод скриншота: назначьте горячую клавишу на команду waylate translate-screenshot",

      settings: "Настройки",
      history: "История",
      model: "Модель",
      from: "С",
      to: "На",
      autoDetect: "Определить язык",
      viewsLabel: "Разделы",
      translationOptionsLabel: "Параметры перевода",
      zoomLabel: "Масштаб интерфейса",
      zoomOut: "Уменьшить масштаб",
      zoomReset: "Сбросить масштаб",
      zoomIn: "Увеличить масштаб",
      moreLanguagesHint: "Введите название, чтобы найти среди всех {count} языков…",
      swapLanguages: "Поменять языки",
      searchLanguage: "Поиск языка",
      source: "Текст",
      translation: "Перевод",
      sourcePlaceholder: "Введите или вставьте текст для перевода",
      translationPlaceholder: "Перевод",
      readSelection: "Взять выделенный текст",
      pasteClipboard: "Вставить из буфера",
      copyTranslation: "Скопировать перевод",
      defaultModel: "Модель по умолчанию",
      defaultModelHint: "Загружается автоматически при запуске Waylate. Выберите API-провайдера (DeepL, Google, Yandex), чтобы не грузить локальную нейросеть и экономить ОЗУ.",
      localModel: "Локальная модель",
      runtimeLoaded: "Загружена",
      runtimeCold: "Ещё не загружена",
      loadingModel: "Загрузка модели...",
      ready: "Готово",
      comingSoon: "Скоро",
      download: "Скачать",
      downloading: "Скачивается",
      startingDownload: "Запуск загрузки",
      verifyingDownload: "Проверка",
      cancel: "Отмена",
      retry: "Повторить",
      device: "Устройство",
      onnxDeviceLabel: "Устройство ONNX",
      ggufDeviceLabel: "Устройство GGUF",
      graphicsCardLabel: "Видеокарта",
      modelNotLoadedYet: "Модель ещё не загружена",
      modelMemory: "Память модели",
      balanced: "Стандартно",
      fast: "Быстрый старт",
      memorySaver: "Экономия памяти",
      idleTimeout: "Тайм-аут",
      minutesShort: "мин",
      advancedLocalBackend: "Дополнительно",
      customLocalHint: "Запустите любой локальный OpenAI-совместимый сервер (Ollama, llama-server, LM Studio и др.) и укажите его адрес ниже. Пример: ollama serve → http://localhost:11434/v1/chat/completions",
      customBackendMode: "Режим подключения",
      externalOpenAi: "Внешний OpenAI-совместимый",
      managedGguf: "Встроенный GGUF",
      openaiEndpoint: "Свой адрес сервера",
      modelName: "Имя модели",
      placeholderLocalModel: "имя-локальной-модели",
      placeholderFolderId: "ID каталога",
      customModelPath: "Путь к GGUF-модели",
      llamaServerPath: "Путь к llama-server",
      promptStyle: "Стиль запроса",
      promptTemplate: "Шаблон запроса",
      contextSize: "Размер контекста",
      chatStyle: "Диалог (Chat)",
      completionStyle: "Дополнение (Completion)",
      privacyApis: "Приватность и API",
      interfaceLanguage: "Язык интерфейса",
      theme: "Тема",
      light: "Светлая",
      dark: "Тёмная",
      saveHistory: "Сохранять историю переводов локально",
      enableDictionary: "Включить словарь (онлайн-поиск слов)",
      vocabulary: "Мой словарь",
      wordDetails: "Значения слова",
      wordFirst: "Ранее не искали в словаре",
      wordSeen: "Запросов в словаре: {count}",
      saveWord: "Добавить в словарь",
      removeSavedWord: "Удалить из словаря",
      dictionaryLoading: "Поиск значений…",
      dictionaryUnavailable: "Словарь недоступен",
      dictionaryEmpty: "Определения для этого слова не найдены.",
      wordSavingError: "Не удалось сохранить слово",
      wordTranslations: "Другие переводы",
      wordSynonyms: "Синонимы",
      dictionaryOnlineNote: "Источник",
      vocabEmpty: "Сохранённых слов пока нет. Переведите одно слово и добавьте его сюда.",
      vocabExport: "Экспорт словаря",
      vocabExported: "Сохранено в",
      autostart: "Запускать Waylate в фоне",
      networkApis: "Разрешить сетевые API-провайдеры",
      apiKeysNote: "Для DeepL, Google и Yandex нужен собственный ключ.",
      apiKeysActivationNote: "Сохраните ключ и включите сетевой доступ ниже — провайдер появится в выборе модели.",
      localModelsGroup: "Локальные модели",
      onlineProvidersGroup: "Онлайн (по API-ключу)",
      deeplKey: "API-ключ DeepL",
      googleKey: "API-ключ Google",
      yandexKey: "API-ключ Yandex",
      yandexFolderId: "ID каталога Yandex",
      localBearer: "Токен локального сервера",
      storedSecret: "Введите новый ключ",
      optionalLocalServer: "Необязательно",
      localHistory: "Локальная история",
      clear: "Очистить",
      historyDisabled: "История выключена. Включите её в настройках, если нужна локальная SQLite-история.",
      noHistory: "Сохранённых переводов пока нет.",
      loading: "Загрузка Waylate...",
      nothingToTranslate: "Нечего переводить.",
      translationCopied: "Перевод скопирован.",
      clipboardError: "Не удалось скопировать. Установлен ли wl-clipboard?",
      settingsSaved: "Настройки сохранены.",
      keySaved: "API-ключ сохранён.",
      keyRemoved: "API-ключ удалён.",
      backendOk: "Перевод работает.",
      translationReady: "Перевод готов.",
      downloaded: "Готово",
      localRuntimeUnavailable: "Локальный переводчик не ответил. Waylate перезапустил его. Попробуйте ещё раз.",
      size: "Размер",
      languages: "Языки",
      diagnostics: "Диагностика",
      noModelsInstalled: "Пока нет готовых моделей для перевода. Скачайте модель в настройках.",
      localModelReadyHint: "Эта модель готова к переводу.",
      localModelMissingHint: "Эта модель не установлена. Скачайте её в настройках.",
      modelInstalledCold: "Модель установлена. Она загрузится в память при первом переводе.",
      modelInstalledWarm: "Модель установлена и уже загружена в память.",
      modelNeedsDownload: "Модель ещё не установлена. Скачайте её ниже.",
      modelNeedsRetry: "Прошлое скачивание не завершилось. Скачайте модель ещё раз.",
      builtInModels: "Встроенные модели",
      runtimeProbe: "Проверить перевод",
      modelDetails: "Подробности",
      savedInSystem: "Сохранён в системе",
      enterNewKey: "Введите новый ключ",
      clearField: "Очистить поле",
      deleteKey: "Удалить сохранённый ключ",
      deleteEntry: "Удалить запись",
      partialDownload: "Скачать заново",
      reinstall: "Переустановить",
      deleteModel: "Удалить",
      openModelFolder: "Открыть папку моделей",
      openConfigFolder: "Открыть папку настроек",
      openLogsFolder: "Открыть папку логов",
      sampleTranslation: "Пробный перевод",
      recentLog: "Последний журнал",
      noRuntimeLog: "Записей в журнале пока нет.",
      modelRamWarning: "Эта модель может быть слишком тяжёлой для этого ПК.",
      accelOnGpu: "Перевод работает на видеокарте — быстро.",
      accelOnCpuTitle: "Перевод работает на процессоре",
      accelOnCpuBody: "Всё работает стабильно, просто чуть медленнее.",
      accelOnCpuBodyGpu: "Обнаружена {gpu} — на ней перевод может работать быстрее.",
      accelLearnMore: "Подробнее",
      accelClose: "Понятно",
      accelInfoTitle: "Ускорение перевода",
      accelInfoBody: "Сейчас перевод работает на процессоре. Это надёжно и работает на любом компьютере, но чуть медленнее.",
      accelInfoBodyGpu: "На компьютере обнаружена видеокарта ({gpu}). На видеокарте перевод выполняется значительно быстрее.",
      accelInfoSoon: "Кнопка быстрого ускорения в одно нажатие появится в следующем обновлении. Пока делать ничего не нужно — перевод и так работает.",
      accelInfoSize: "Это разовая загрузка примерно на 4 ГБ (графический рантайм и более быстрая модель). Лучше использовать Wi-Fi. После завершения потребуется перезапуск.",
      accelVulkanInfoSize: "Скачает ~31 МБ Vulkan-рантайма. Если GGUF-модели ещё нет — также скачает Hy-MT2 1.8B (~1,1 ГБ). Перезапуск не нужен.",
      accelVulkanWorking: "Настройка Vulkan на видеокарте…",
      accelInfoAction: "Ускорить",
      accelCancel: "Не сейчас",
      accelWorking: "Настройка видеокарты…",
      accelNoCancel: "Эту загрузку нельзя отменить — дождитесь завершения.",
      accelErrorTitle: "Не получилось включить",
      accelRetry: "Попробовать снова",
      accelDisable: "Вернуться на процессор",
      accelStalledTitle: "Видеокарта включена, но перевод всё ещё на процессоре",
      accelStalledBody: "Не удалось загрузить библиотеки видеокарты, поэтому используется процессор.",
      runningSummaryCpu: "Сейчас работает на: процессоре",
      runningSummaryGpu: "Сейчас работает на: {gpu}",
      accelReadyRestart: "Ускорение готово. Перезапустите Waylate для переключения на видеокарту.",
      accelRestartNow: "Перезапустить",
      keySave: "Сохранить",
      modelsUnloaded: "Модели выгружены из памяти.",
      unloadModel: "Выгрузить модель из памяти",
      recentLanguages: "Недавние",
      apiKeysStorageNote: "Ключи хранятся только в системной связке ключей на этом компьютере — не в файлах приложения и не в сети.",
      footerToggle: "Показать/скрыть детали",
    },
    sk: {
      translate: "Preložiť",
      aiTitle: "Opýtať sa AI",
      aiEnabled: "Zapnúť AI asistenta",
      aiProvider: "Názov pripojenia",
      aiBaseUrl: "Adresa API (Base URL)",
      aiModel: "ID modelu",
      aiChooseModel: "Dostupné modely",
      aiManualModel: "Zadať ID modelu ručne",
      aiReasoningEffort: "Úroveň uvažovania",
      aiReasoningDefault: "Predvolené nastavenie poskytovateľa",
      aiReasoningNone: "Vypnúť (ak je podporované)",
      aiReasoningMinimal: "Minimálna",
      aiReasoningLow: "Nízka",
      aiReasoningMedium: "Stredná",
      aiReasoningHigh: "Vysoká",
      aiReasoningXhigh: "Veľmi vysoká",
      aiReasoningHint: "Nie všetky modely tieto úrovne podporujú. Nepodporovaná hodnota môže spôsobiť chybu API.",
      aiReasoningDetails: "Uvažovanie modelu (ak sa vracia)",
      aiAnswerTruncated: "Model dosiahol limit výstupu; odpoveď môže byť neúplná.",
      aiTimeout: "Časový limit (sekundy)",
      aiKey: "API kľúč (nepovinné)",
      aiSaveKey: "Uložiť kľúč",
      aiClearKey: "Odstrániť kľúč",
      aiFindModels: "Načítať modely",
      aiTestModel: "Otestovať model",
      aiConnectionOk: "Model úspešne odpovedal.",
      aiModelsFound: "Dostupné modely: {count}",
      aiNoModels: "Žiadne modely — zadajte ID ručne",
      aiPrompt: "Systémový prompt ({target_language} určuje jazyk odpovede)",
      aiResetPrompt: "Obnoviť prompt",
      aiQuestion: "Otázka alebo doplnenie (nepovinné)",
      aiQuestionHint: "Zadajte otázku alebo nechajte prázdne na vysvetlenie",
      aiContextHint: "Zdrojový text sa vždy používa.",
      aiExplain: "Vysvetliť text",
      aiAutoExplain: "Vysvetlenie",
      aiSend: "Opýtať sa",
      aiSending: "Čakám...",
      aiAnswer: "Odpoveď AI",
      aiNotice: "Vzdialené AI služby môžu účtovať poplatky a dostanú odoslaný text.",
      aiBackend: "Poskytovateľ",
      aiBackendOpencode: "OpenCode (bezplatné modely)",
      aiBackendAgy: "Antigravity CLI (agy)",
      aiBackendApi: "API kľúč (Google AI Studio, OpenRouter, Ollama…)",
      aiOpencodeHint: "Spúšťa oficiálne OpenCode CLI v sandboxe: nevidí vaše súbory, ale má prístup k sieti vrátane lokálnych služieb na tomto počítači. Bezplatné modely majú limity a text alebo snímka sa odošle poskytovateľovi modelu. Vyžaduje nainštalované opencode a bubblewrap.",
      aiAgyHint: "Spúšťa oficiálne Antigravity CLI (agy -p) s vaším Google účtom. Len na občasné otázky: časté automatické volania môžu účet obmedziť. Snímky obrazovky sa do agy neposielajú.",
      aiApiHint: "Ľubovoľné OpenAI-kompatibilné API. Pre Google AI Studio zadajte https://generativelanguage.googleapis.com/v1beta/openai a svoj API kľúč.",
      aiScreenshotHint: "Preklad snímky obrazovky: priraďte skratku k príkazu waylate translate-screenshot",

      settings: "Nastavenia",
      history: "História",
      model: "Model",
      from: "Z",
      to: "Do",
      autoDetect: "Rozpoznať jazyk",
      viewsLabel: "Zobrazenia",
      translationOptionsLabel: "Možnosti prekladu",
      zoomLabel: "Priblíženie rozhrania",
      zoomOut: "Zmenšiť",
      zoomReset: "Obnoviť priblíženie",
      zoomIn: "Zväčšiť",
      moreLanguagesHint: "Píšte pre hľadanie zo všetkých {count} jazykov…",
      swapLanguages: "Vymeniť jazyky",
      searchLanguage: "Hľadať jazyk",
      source: "Text",
      translation: "Preklad",
      sourcePlaceholder: "Napíšte alebo vložte text na preklad",
      translationPlaceholder: "Preklad",
      readSelection: "Použiť vybraný text",
      pasteClipboard: "Vložiť zo schránky",
      copyTranslation: "Kopírovať preklad",
      defaultModel: "Predvolený model",
      defaultModelHint: "Automaticky sa načíta pri spustení Waylate. Vyberte API poskytovateľa (DeepL, Google, Yandex), aby sa nenačítala lokálna neurónová sieť a ušetrila sa RAM.",
      localModel: "Lokálny model",
      runtimeLoaded: "Nahratý",
      runtimeCold: "Ešte nie je nahratý",
      loadingModel: "Načítava sa model...",
      ready: "Pripravené",
      comingSoon: "Už čoskoro",
      download: "Stiahnuť",
      downloading: "Sťahuje sa",
      startingDownload: "Spúšťa sa sťahovanie",
      verifyingDownload: "Overuje sa",
      cancel: "Zrušiť",
      retry: "Skúsiť znova",
      device: "Zariadenie",
      onnxDeviceLabel: "Zariadenie ONNX",
      ggufDeviceLabel: "Zariadenie GGUF",
      graphicsCardLabel: "Grafická karta",
      modelNotLoadedYet: "Model ešte nie je načítaný",
      modelMemory: "Pamäť modelu",
      balanced: "Vyvážený",
      fast: "Rýchly štart",
      memorySaver: "Šetrenie pamäte",
      idleTimeout: "Časový limit",
      minutesShort: "min",
      advancedLocalBackend: "Pokročilé",
      customLocalHint: "Spustite ľubovoľný lokálny OpenAI-kompatibilný server (Ollama, llama-server, LM Studio a pod.) a zadajte jeho adresu nižšie. Príklad: ollama serve → http://localhost:11434/v1/chat/completions",
      customBackendMode: "Vlastný režim",
      externalOpenAi: "Externý OpenAI-kompatibilný",
      managedGguf: "Spravovaný GGUF",
      openaiEndpoint: "Vlastný endpoint",
      modelName: "Názov modelu",
      placeholderLocalModel: "lokálny-model-prekladu",
      placeholderFolderId: "ID priečinka",
      customModelPath: "Cesta ku GGUF modelu",
      llamaServerPath: "Cesta k llama-server",
      promptStyle: "Štýl promptu",
      promptTemplate: "Šablóna promptu",
      contextSize: "Veľkosť kontextu",
      chatStyle: "Chat",
      completionStyle: "Dopĺňanie (Completion)",
      privacyApis: "Súkromie a API",
      interfaceLanguage: "Jazyk rozhrania",
      theme: "Téma",
      light: "Svetlá",
      dark: "Tmavá",
      saveHistory: "Ukladať históriu prekladov lokálne",
      enableDictionary: "Zapnúť slovník (online vyhľadávanie)",
      vocabulary: "Môj slovník",
      wordDetails: "Významy slova",
      wordFirst: "Zatiaľ nevyhľadané v slovníku",
      wordSeen: "Vyhľadania v slovníku: {count}",
      saveWord: "Pridať do slovníka",
      removeSavedWord: "Odstrániť zo slovníka",
      dictionaryLoading: "Načítavam významy…",
      dictionaryUnavailable: "Slovník nie je dostupný",
      dictionaryEmpty: "Pre toto slovo sa nenašli definície.",
      wordSavingError: "Slovo sa nepodarilo uložiť",
      wordTranslations: "Ďalšie preklady",
      wordSynonyms: "Synonymá",
      dictionaryOnlineNote: "Zdroj",
      vocabEmpty: "Zatiaľ nemáte uložené slová. Preložte jedno slovo a pridajte ho.",
      vocabExport: "Export slovníka",
      vocabExported: "Uložené do",
      autostart: "Spúšťať Waylate na pozadí",
      networkApis: "Povoliť sieťových API poskytovateľov",
      apiKeysNote: "DeepL, Google a Yandex potrebujú vlastný kľúč.",
      apiKeysActivationNote: "Uložte kľúč a nižšie zapnite sieťový prístup — poskytovateľ sa pridá do výberu modelu.",
      localModelsGroup: "Lokálne modely",
      onlineProvidersGroup: "Online (API kľúč)",
      deeplKey: "API kľúč DeepL",
      googleKey: "API kľúč Google",
      yandexKey: "API kľúč Yandex",
      yandexFolderId: "ID priečinka Yandex",
      localBearer: "Lokálny prístupový token",
      storedSecret: "Zadajte nový kľúč",
      optionalLocalServer: "Voliteľné",
      localHistory: "Lokálna história",
      clear: "Vymazať",
      historyDisabled: "História je vypnutá. Zapnite ju v nastaveniach, ak chcete lokálnu SQLite históriu.",
      noHistory: "Zatiaľ nie sú uložené žiadne preklady.",
      loading: "Načítava sa Waylate...",
      nothingToTranslate: "Nie je čo preložiť.",
      translationCopied: "Preklad skopírovaný.",
      clipboardError: "Nepodarilo sa skopírovať. Je nainštalovaný wl-clipboard?",
      settingsSaved: "Nastavenia uložené.",
      keySaved: "API kľúč uložený.",
      keyRemoved: "API kľúč odstránený.",
      backendOk: "Preklad funguje.",
      translationReady: "Preklad je pripravený.",
      downloaded: "Pripravené",
      localRuntimeUnavailable: "Lokálny prekladač neodpovedal. Waylate ho reštartoval. Skúste to ešte raz.",
      size: "Veľkosť",
      languages: "Jazyky",
      diagnostics: "Diagnostika",
      noModelsInstalled: "Zatiaľ nie je pripravený žiadny prekladový model. Stiahnite model v nastaveniach.",
      localModelReadyHint: "Tento model je pripravený na preklad.",
      localModelMissingHint: "Tento model nie je nainštalovaný. Stiahnite ho v nastaveniach.",
      modelInstalledCold: "Model je nainštalovaný. Do pamäte sa načíta pri prvom preklade.",
      modelInstalledWarm: "Model je nainštalovaný a už je načítaný v pamäti.",
      modelNeedsDownload: "Model ešte nie je nainštalovaný. Stiahnite ho nižšie.",
      modelNeedsRetry: "Predchádzajúce sťahovanie sa nedokončilo. Stiahnite model znova.",
      builtInModels: "Vstavané modely",
      runtimeProbe: "Skontrolovať lokálny preklad",
      modelDetails: "Podrobnosti",
      savedInSystem: "Uložené v systéme",
      enterNewKey: "Zadajte nový kľúč",
      clearField: "Vymazať pole",
      deleteKey: "Odstrániť uložený kľúč",
      deleteEntry: "Odstrániť záznam",
      partialDownload: "Stiahnuť znova",
      reinstall: "Nainštalovať znova",
      deleteModel: "Odstrániť",
      openModelFolder: "Otvoriť priečinok modelov",
      openConfigFolder: "Otvoriť priečinok nastavení",
      openLogsFolder: "Otvoriť priečinok logov",
      sampleTranslation: "Skúšobný preklad",
      recentLog: "Posledný záznam behu",
      noRuntimeLog: "Zatiaľ nie sú žiadne logy.",
      modelRamWarning: "Tento model môže byť pre tento počítač príliš ťažký.",
      accelOnGpu: "Preklad beží na grafickej karte — pekne rýchlo.",
      accelOnCpuTitle: "Preklad beží na procesore",
      accelOnCpuBody: "Funguje to dobre, len o čosi pomalšie.",
      accelOnCpuBodyGpu: "Zistená karta {gpu} — preklad na nej môže byť rýchlejší.",
      accelLearnMore: "Viac info",
      accelClose: "Rozumiem",
      accelInfoTitle: "Ako zrýchliť preklad",
      accelInfoBody: "Preklad teraz vždy používa procesor. Je to spoľahlivé a funguje na každom počítači — len o čosi pomalšie.",
      accelInfoBodyGpu: "Počítač má grafickú kartu ({gpu}). Grafické karty vedia prekladať oveľa rýchlejšie.",
      accelInfoSoon: "Tlačidlo „Zrýchliť“ na jedno kliknutie čoskoro pribudne v aktualizácii. Zatiaľ nemusíte robiť nič — preklad funguje ďalej.",
      accelInfoSize: "Je to jednorazové stiahnutie približne 4 GB (grafický runtime a rýchlejší model). Najlepšie cez Wi-Fi. Keď bude všetko pripravené, aplikácia sa sama reštartuje.",
      accelVulkanInfoSize: "Stiahne ~31 MB Vulkan runtime. Ak ešte nemáte GGUF model, stiahne aj Hy-MT2 1.8B (~1,1 GB). Reštart nie je potrebný.",
      accelVulkanWorking: "Nastavuje sa Vulkan na grafickej karte…",
      accelInfoAction: "Zrýchliť",
      accelCancel: "Možno neskôr",
      accelWorking: "Nastavuje sa grafická karta…",
      accelNoCancel: "Toto sťahovanie sa nedá zrušiť — počkajte, kým sa dokončí.",
      accelErrorTitle: "Nepodarilo sa zapnúť",
      accelRetry: "Skúsiť znova",
      accelDisable: "Späť na procesor",
      accelStalledTitle: "Grafická karta je zapnutá, ale preklad stále beží na procesore",
      accelStalledBody: "Grafický runtime sa nepodarilo načítať, preto sa Waylate vrátil na procesor.",
      runningSummaryCpu: "Momentálne beží na: procesore",
      runningSummaryGpu: "Momentálne beží na: {gpu}",
      accelReadyRestart: "Zrýchlenie je pripravené. Reštartujte Waylate na prepnutie na GPU.",
      accelRestartNow: "Reštartovať",
      keySave: "Uložiť",
      modelsUnloaded: "Modely uvoľnené z pamäte.",
      unloadModel: "Uvoľniť model z pamäte",
      recentLanguages: "Nedávne",
      apiKeysStorageNote: "Kľúče sú uložené iba v systémovom úložisku hesiel v tomto počítači — nie v súboroch aplikácie ani online.",
      footerToggle: "Zobraziť/skryť detaily",
    },
  } as const;

  onMount(() => {
    let unlisten: (() => void) | undefined;
    let unlistenDownload: (() => void) | undefined;
    let unlistenTranslation: (() => void) | undefined;
    const savedScale = Number(localStorage.getItem("waylate-ui-scale"));
    setUiScale(Number.isFinite(savedScale) && savedScale >= 1 ? savedScale : 1);
    try {
      const savedRecent = JSON.parse(localStorage.getItem("waylate-recent-langs") ?? "[]");
      if (Array.isArray(savedRecent)) recentLangs = savedRecent.filter((c) => typeof c === "string").slice(0, 5);
    } catch {
      recentLangs = [];
    }
    footerCollapsed = localStorage.getItem("waylate-footer-collapsed") === "1";
    const handleKeydown = (event: KeyboardEvent) => {
      if (!event.ctrlKey) return;
      if (event.key === "+" || event.key === "=") {
        event.preventDefault();
        setUiScale(uiScale + 0.1);
      } else if (event.key === "-") {
        event.preventDefault();
        setUiScale(uiScale - 0.1);
      } else if (event.key === "0") {
        event.preventDefault();
        setUiScale(1);
      }
    };
    const handleWheel = (event: WheelEvent) => {
      if (!event.ctrlKey) return;
      event.preventDefault();
      setUiScale(uiScale + (event.deltaY < 0 ? 0.1 : -0.1));
    };
    const handleDocumentClick = (event: MouseEvent) => {
      if ((event.target as Element | null)?.closest(".combo")) return;
      sourceLanguageOpen = false;
      targetLanguageOpen = false;
    };
    window.addEventListener("keydown", handleKeydown);
    window.addEventListener("wheel", handleWheel, { passive: false });
    document.addEventListener("click", handleDocumentClick);
    void (async () => {
      await refresh();
      await consumePending();
      unlisten = await listen("waylate-pending", consumePending);
      unlistenDownload = await listen<DownloadProgress>("model-download-progress", (event) => {
        if (event.payload.modelId === "gpu-runtime" || event.payload.modelId === "vulkan-runtime") {
          gpuProgress = event.payload.progress;
          gpuMessage = event.payload.message;
          return;
        }
        downloadState = event.payload;
      });
      unlistenTranslation = await listen<TranslationProgress>("translation-progress", (event) => {
        if (!translating) return;
        translatedText = event.payload.translatedText;
      });
    })();
    return () => {
      unlisten?.();
      unlistenDownload?.();
      unlistenTranslation?.();
      window.removeEventListener("keydown", handleKeydown);
      window.removeEventListener("wheel", handleWheel);
      document.removeEventListener("click", handleDocumentClick);
    };
  });

  onDestroy(() => {
    window.clearTimeout(translateTimer);
    window.clearTimeout(detectTimer);
    window.clearTimeout(configSaveTimer);
    window.clearTimeout(helpCloseTimer);
  });

  function isSelectedModelReadyForAutoTranslate() {
    if (!config || !selectedModel) return false;
    if (networkProviderIds.has(config.modelId)) return true;
    if (config.modelId === "custom-local") {
      return config.customBackendMode === "managed-gguf"
        ? Boolean(config.customModelPath.trim())
        : Boolean(config.openaiEndpoint.trim());
    }
    return specModelState(selectedModel.id) === "installed" || isModelInstalled(selectedModel.id);
  }

  async function detectLiveLanguage(text: string) {
    if (!config || config.sourceLang !== "auto") return;
    const trimmed = text.trim();
    if (!trimmed) {
      detectedSourceLang = null;
      return;
    }
    const seq = ++detectSeq;
    try {
      const detected = await invoke<DetectedLanguage | null>("detect_language", {
        text: trimmed,
        modelId: config.modelId,
      });
      if (seq !== detectSeq || config?.sourceLang !== "auto" || sourceText.trim() !== trimmed) {
        return;
      }
      detectedSourceLang = detected?.modelCode ?? null;
    } catch {
      // Live detection is best-effort; translate_text still runs detection.
    }
  }

  function scheduleAutoTranslate(immediate = false) {
    if (typeof window === "undefined") return;
    window.clearTimeout(translateTimer);
    window.clearTimeout(detectTimer);
    const trimmed = sourceText.trim();
    if (!trimmed) {
      translateSeq++;
      detectSeq++;
      translatedText = "";
      detectedSourceLang = null;
      error = "";
      status = "";
      return;
    }
    if (config?.sourceLang === "auto") {
      detectTimer = window.setTimeout(() => {
        void detectLiveLanguage(sourceText);
      }, immediate ? 0 : 120);
    }
    if (!isSelectedModelReadyForAutoTranslate()) return;
    translateTimer = window.setTimeout(() => {
      void translate();
    }, immediate ? 60 : 450);
  }

  function setUiScale(next: number) {
    uiScale = Math.min(1.8, Math.max(0.75, Math.round(next * 10) / 10));
    document.documentElement.style.setProperty("--ui-scale", String(uiScale));
    localStorage.setItem("waylate-ui-scale", String(uiScale));
  }

  async function refresh() {
    snapshot = await invoke<Snapshot>("get_snapshot");
    modelProfiles = await invoke<ModelCatalogEntry[]>("list_model_profiles");
    modelStatuses = Object.fromEntries(
      await Promise.all(
        modelProfiles.map(async (model) => [model.id, installStateKind(await invoke("get_model_status", { profileId: model.id }))]),
      ),
    );
    config = structuredClone(snapshot.config);
    configSignature = configStateSignature(snapshot.config);
    const available = availableTranslateModels(snapshot, config);
    if (config && available.length && !available.some((model) => model.id === config?.modelId)) {
      changeModel(available[0].id);
    }
  }

  async function loadRuntimeLog(name: string) {
    runtimeLogLoading = true;
    runtimeLogName = name;
    try {
      runtimeLogText = await invoke<string>("read_runtime_log", { name });
    } catch (err) {
      runtimeLogText = String(err);
    } finally {
      runtimeLogLoading = false;
    }
  }

  async function consumePending() {
    const pending = await invoke<PendingRequest | null>("take_pending_request");
    if (!pending) return;
    if (pending.mode === "settings") {
      tab = "settings";
      return;
    }
    tab = "translate";
    sourceText = pending.sourceText ?? "";
    translatedText = "";
    status = pending.notice ?? "";
    if (sourceText.trim()) {
      await translate();
    }
  }

  async function translate() {
    if (!config) return;
    window.clearTimeout(translateTimer);
    const seq = ++translateSeq;
    const requestedWord = config.dictionaryEnabled ? getSingleWord(sourceText) : null;
    const requestedSource = config.sourceLang;
    const requestedTarget = config.targetLang;
    const requestedModel = config.modelId;
    const requestedText = sourceText;
    dictionaryTranslatedKey = "";
    error = "";
    status = "";
    probeResult = "";
    if (!requestedText.trim()) {
      translatedText = "";
      error = t("nothingToTranslate");
      return;
    }
    if (selectedModel && isLocalProfile(config.modelId) && !isModelInstalled(selectedModel.id) && specModelState(selectedModel.id) !== "installed") {
      error = t("localModelMissingHint");
      return;
    }
    if (isLocalProfile(config.modelId)) {
      status = snapshot?.runtime.selectedModelLoaded ? t("runtimeLoaded") : t("loadingModel");
    }
    translating = true;
    try {
      const response = await invoke<{
        translatedText: string;
        providerLabel: string;
        warning?: string;
        detectedSourceLang?: string | null;
      }>(
        "translate_text",
        {
          request: {
            text: requestedText,
            sourceLang: requestedSource,
            targetLang: requestedTarget,
            modelId: requestedModel,
          },
        },
      );
      if (seq !== translateSeq) return;
      translatedText = response.translatedText;
      status = response.warning ?? t("translationReady");
      detectedSourceLang = requestedSource === "auto" ? response.detectedSourceLang ?? null : null;
      if (config.historyEnabled && snapshot) {
        try {
          const history = await invoke<HistoryEntry[]>("get_history");
          if (snapshot) snapshot = { ...snapshot, history };
        } catch {
          // Do not surface history reload failures after translation succeeded.
        }
      }
      if (requestedWord && config?.dictionaryEnabled && getSingleWord(sourceText) === requestedWord && config.sourceLang === requestedSource && config.targetLang === requestedTarget && config.modelId === requestedModel) {
        dictionaryTranslatedKey = `${requestedWord.toLocaleLowerCase()}|${requestedSource}|${requestedTarget}|${requestedModel}`;
        void loadDictionaryDetails(requestedWord, requestedSource === "auto" ? detectedSourceLang || "auto" : requestedSource, requestedTarget, response.translatedText);
      }
    } catch (err) {
      if (seq === translateSeq) error = friendlyErrorMessage(err);
    } finally {
      if (seq === translateSeq) translating = false;
    }
  }

  function getSingleWord(text: string): string | null {
    const word = text.trim();
    return Array.from(word).length <= 64 && /^[\p{L}](?:[\p{L}\p{M}\p{N}'’-]*[\p{L}])?$/u.test(word)
      ? word : null;
  }

  async function checkWordStatus(word: string, language: string, key: string) {
    try {
      const result = await invoke<WordStatus>("dictionary_word_status", { word, language });
      if (wordKey === key && config?.dictionaryEnabled) wordStatus = result;
    } catch {
      // A new word or temporarily locked database must never block translation.
    }
  }

  async function loadDictionaryDetails(word: string, language: string, targetLang: string, translation: string) {
    const request = ++dictionaryLookupRequest;
    dictionaryResult = null;
    dictionaryError = "";
    dictionaryLoading = true;
    try {
      const result = await invoke<DictionaryResult>("lookup_dictionary_word", { word, language, targetLang, translation });
      if (request !== dictionaryLookupRequest || !config?.dictionaryEnabled || getSingleWord(sourceText) !== word) return;
      dictionaryResult = result;
      wordStatus = { seenCount: result.previousLookups, saved: result.saved };
    } catch (err) {
      if (request === dictionaryLookupRequest && config?.dictionaryEnabled) {
        dictionaryError = `${t("dictionaryUnavailable")}: ${String(err)}`;
      }
    } finally {
      if (request === dictionaryLookupRequest) dictionaryLoading = false;
    }
  }

  async function toggleSavedWord() {
    if (!config?.dictionaryEnabled || !singleWord || !translatedText.trim() || dictionaryTranslatedKey !== translationWordKey) return;
    const saved = !(dictionaryResult?.saved ?? wordStatus?.saved ?? false);
    const meaning = dictionaryResult?.meanings[0];
    try {
      await invoke("save_vocabulary_word", {
        word: singleWord,
        language: dictionaryResult?.language ?? (config.sourceLang === "auto" ? detectedSourceLang || "auto" : config.sourceLang),
        translation: translatedText,
        definition: meaning?.definition ?? "",
        example: meaning?.examples[0] ?? "",
        saved,
      });
      wordStatus = { seenCount: wordStatus?.seenCount ?? 0, saved };
      if (dictionaryResult) dictionaryResult = { ...dictionaryResult, saved };
      await loadVocabulary();
    } catch (err) {
      dictionaryError = `${t("wordSavingError")}: ${String(err)}`;
    }
  }

  async function loadVocabulary() {
    if (!config?.dictionaryEnabled) return;
    try {
      vocabulary = await invoke<VocabularyItem[]>("list_vocabulary");
      vocabularyError = "";
    } catch (err) {
      vocabularyError = String(err);
    }
  }

  function openVocabulary() {
    tab = "vocabulary";
    exportPath = "";
    void loadVocabulary();
  }

  async function removeVocabularyWord(item: VocabularyItem) {
    try {
      await invoke("save_vocabulary_word", {
        word: item.word, language: item.language, translation: "", definition: "", example: "", saved: false,
      });
      if (dictionaryResult?.word.toLocaleLowerCase() === item.word.toLocaleLowerCase() && dictionaryResult.language === item.language) {
        dictionaryResult = { ...dictionaryResult, saved: false };
      }
      if (singleWord?.toLocaleLowerCase() === item.word.toLocaleLowerCase()) {
        wordStatus = { seenCount: wordStatus?.seenCount ?? item.seenCount, saved: false };
      }
      await loadVocabulary();
    } catch (err) {
      vocabularyError = String(err);
    }
  }

  async function exportSavedWords(format: "json" | "csv" | "tsv") {
    try {
      exportPath = await invoke<string>("export_vocabulary", { format });
      vocabularyError = "";
    } catch (err) {
      vocabularyError = String(err);
    }
  }

  async function pasteSelection() {
    error = "";
    try {
      sourceText = await invoke<string>("read_selection_text");
      if (sourceText.trim()) scheduleAutoTranslate(true);
    } catch (err) {
      error = String(err);
    }
  }

  async function pasteClipboard() {
    error = "";
    try {
      sourceText = await invoke<string>("read_clipboard_text");
      if (sourceText.trim()) scheduleAutoTranslate(true);
    } catch (err) {
      error = String(err);
    }
  }

  async function copyTranslation() {
    if (!translatedText.trim()) return;
    try {
      await invoke("write_clipboard_text", { text: translatedText });
      status = t("translationCopied");
    } catch (err) {
      error = t("clipboardError");
    }
  }

  async function swapLanguages() {
    if (!config) return;
    // "auto" itself can't become a target language, so swap using the language DeepL/Google/
    // Yandex actually detected for the last translation instead.
    const currentSource = config.sourceLang === "auto" ? detectedSourceLang : config.sourceLang;
    if (!currentSource) return;
    const nextSource = config.targetLang;
    config.targetLang = currentSource;
    config.sourceLang = nextSource;
    detectedSourceLang = null;
    if (translatedText.trim()) {
      sourceText = translatedText;
      translatedText = "";
      await translate();
    }
  }

  function changeModel(modelId: string) {
    if (!config || !snapshot) return;
    detectedSourceLang = null;
    const nextModel = modelProfiles.find((model) => model.id === modelId)
      ?? snapshot.catalog.find((model) => model.id === modelId);
    if (!nextModel) return;
    config.modelId = modelId;
    const nextLanguages = normalizedLanguages(nextModel);
    config.sourceLang = closestLanguage(config.sourceLang, nextLanguages, true);
    config.targetLang = closestLanguage(config.targetLang, nextLanguages, false);
    // Online providers (DeepL/Google/Yandex) auto-detect the source, so default to "auto"
    // and let the user translate without picking a source language every time.
    if (networkProviderIds.has(modelId) && nextLanguages.some((l) => l.code === "auto")) {
      config.sourceLang = "auto";
    }
  }

  function closestLanguage(current: string, nextLanguages: UiLanguageOption[], allowAuto: boolean) {
    const available = new Set(nextLanguages.map((language) => language.code));
    const aliases = languageAliases[current] ?? [current];
    const match = aliases.find((code) => available.has(code));
    if (match) return match;
    if (allowAuto && available.has("auto")) return "auto";
    return nextLanguages.find((language) => language.code !== "auto")?.code ?? current;
  }

  async function saveKey(provider: SecretProvider, value: string) {
    error = "";
    const trimmed = value.trim();
    if (!trimmed) return;
    try {
      if (provider === "ai-assistant") await persistConfig(false);
      await invoke("save_api_key", { provider, key: trimmed });
      if (provider === "deepl") deeplKey = "";
      if (provider === "google") googleKey = "";
      if (provider === "yandex") yandexKey = "";
      if (provider === "openai-compatible") localKey = "";
      if (provider === "ai-assistant") aiKey = "";
      // Saving a network key without enabling the providers would leave it unused, so turn
      // the network providers on automatically — that is clearly what the user intended.
      if (config && !["openai-compatible", "ai-assistant"].includes(provider) && !config.apiProviderEnabled) {
        config.apiProviderEnabled = true;
        await persistConfig(false);
      }
      await refresh();
      status = t("keySaved");
    } catch (err) {
      error = String(err);
    }
  }

  async function clearKey(provider: SecretProvider) {
    error = "";
    try {
      if (provider === "ai-assistant") await persistConfig(false);
      await invoke("clear_api_key", { provider });
      if (provider === "deepl") deeplKey = "";
      if (provider === "google") googleKey = "";
      if (provider === "yandex") yandexKey = "";
      if (provider === "openai-compatible") localKey = "";
      if (provider === "ai-assistant") aiKey = "";
      await refresh();
      status = t("keyRemoved");
    } catch (err) {
      error = String(err);
    }
  }

  async function fetchAiModels() {
    if (!config?.assistantEnabled || aiModelLoading) return;
    aiModelLoading = true;
    aiTestStatus = "";
    try {
      await persistConfig(false);
      aiModels = await invoke<string[]>("assistant_models");
      if (config && !config.assistantModel.trim() && aiModels.length) {
        config.assistantModel = aiModels[0];
      }
      aiManualModelEntry = !aiModels.includes(config?.assistantModel ?? "");
      aiTestStatus = aiModels.length ? t("aiModelsFound").replace("{count}", String(aiModels.length)) : t("aiNoModels");
    } catch (err) {
      aiModels = [];
      aiManualModelEntry = true;
      aiTestStatus = String(err);
    } finally {
      aiModelLoading = false;
    }
  }

  function selectAiBackend(event: Event) {
    if (!config) return;
    const provider = (event.currentTarget as HTMLSelectElement).value;
    if (provider === config.assistantProvider) return;
    config.assistantProvider = provider;
    // Model ids are provider-specific: start each provider from a sensible default.
    config.assistantModel = provider === "opencode" ? "opencode/deepseek-v4.1-flash-free" : "";
    aiModels = [];
    aiManualModelEntry = provider === "api";
    aiTestStatus = "";
  }

  function selectAiModel(event: Event) {
    if (!config) return;
    const id = (event.currentTarget as HTMLSelectElement).value;
    if (id === "__manual__") {
      aiManualModelEntry = true;
      return;
    }
    aiManualModelEntry = false;
    config.assistantModel = id;
  }

  async function testAiConnection() {
    if (!config?.assistantEnabled || (config.assistantProvider === "api" && !config.assistantModel.trim()) || aiModelLoading) return;
    aiModelLoading = true;
    aiTestStatus = "";
    try {
      await persistConfig(false);
      await invoke<{ text: string }>("assistant_ask", {
        request: {
          question: "Reply with the single word OK.",
          context: "",
          targetLanguage: languageLabel(config.targetLang),
        },
      });
      aiTestStatus = t("aiConnectionOk");
    } catch (err) {
      aiTestStatus = String(err);
    } finally {
      aiModelLoading = false;
    }
  }

  function storeAiTurn(key: string, turn: AiTurn) {
    const next = { ...aiChats };
    const turns = (next[key] ?? []).concat(turn).slice(-6);
    delete next[key];
    next[key] = turns;
    while (Object.keys(next).length > 20) {
      delete next[Object.keys(next)[0]];
    }
    aiChats = next;
  }

  async function askAi() {
    if (!config?.assistantEnabled || (config.assistantProvider === "api" && !config.assistantModel.trim())) return;
    const key = aiContextKey;
    const context = sourceText;
    const question = aiQuestion.trim();
    const existing = [...(aiChats[key] ?? [])];
    if (aiPending[key] || (!question && (!context.trim() || existing.length))) return;
    const prompt = question || AI_EXPLANATION;
    const history = existing.flatMap((turn) => [
      { role: "user", content: turn.prompt },
      { role: "assistant", content: turn.answer.slice(0, 12000) },
    ]);
    aiPending = { ...aiPending, [key]: true };
    aiChatErrors = { ...aiChatErrors, [key]: "" };
    try {
      await persistConfig(false);
      const response = await invoke<{ text: string; reasoning?: string | null; truncated: boolean }>("assistant_ask", {
        request: { question, context, targetLanguage: languageLabel(config.targetLang), history },
      });
      if (response.text.trim()) {
        storeAiTurn(key, {
          question,
          prompt,
          answer: response.text,
          reasoning: response.reasoning ?? null,
          truncated: response.truncated,
        });
        if (aiContextKey === key && aiQuestion.trim() === question) aiQuestion = "";
      }
    } catch (err) {
      aiChatErrors = { ...aiChatErrors, [key]: String(err) };
    } finally {
      const pending = { ...aiPending };
      delete pending[key];
      aiPending = pending;
    }
  }

  function resetAiPrompt() {
    if (config) config.assistantSystemPrompt = "You are a concise language-learning assistant. Explain the source text and answer questions in {target_language}, unless asked otherwise. Use plain text only: no Markdown, headings, bullet lists, tables or code fences. Usually answer in 2-4 short sentences; provide examples only when useful. For follow-ups, answer directly without repeating earlier explanations. Expand only when asked for detail.";
  }

  async function unloadModels() {
    if (unloadingModels) return;
    unloadingModels = true;
    error = "";
    try {
      await invoke("unload_models");
      await refresh();
      status = t("modelsUnloaded");
    } catch (err) {
      error = String(err);
    } finally {
      unloadingModels = false;
    }
  }

  function toggleFooter() {
    footerCollapsed = !footerCollapsed;
    if (typeof localStorage !== "undefined") {
      localStorage.setItem("waylate-footer-collapsed", footerCollapsed ? "1" : "0");
    }
  }

  async function downloadModel(modelId: string) {
    if (!config) return;
    downloading = true;
    error = "";
    status = "";
    probeResult = "";
    await persistConfig(false);
    downloadState = {
      modelId,
      status: "starting",
      message: t("startingDownload"),
      progress: 0.02,
      downloadedBytes: 0,
    };
    try {
      const path = await invoke<string>("install_model", { profileId: modelId });
      await refresh();
      downloadState = {
        modelId,
        status: "done",
        message: t("downloaded"),
        progress: 1,
        downloadedBytes: downloadState?.downloadedBytes ?? 0,
        totalBytes: downloadState?.totalBytes,
      };
      status = `${t("downloaded")}: ${path}`;
    } catch (err) {
      error = friendlyErrorMessage(err);
    } finally {
      downloading = false;
    }
  }

  async function removeModel(modelId: string): Promise<boolean> {
    downloading = true;
    error = "";
    status = "";
    probeResult = "";
    try {
      await invoke("uninstall_model", { profileId: modelId });
      if (downloadState?.modelId === modelId) {
        downloadState = null;
      }
      // Optimistic update so the card switches to Download immediately
      modelStatuses = { ...modelStatuses, [modelId]: "notInstalled" };
      await refresh();
      status = t("settingsSaved");
      return true;
    } catch (err) {
      error = friendlyErrorMessage(err);
      return false;
    } finally {
      downloading = false;
    }
  }

  async function reinstallModel(modelId: string) {
    // Use removeModel's own result instead of reading the shared `error`, which another
    // event handler could change between the two awaits (TOCTOU).
    const removed = await removeModel(modelId);
    if (!removed) return;
    await downloadModel(modelId);
  }

  async function revealLogsDir() {
    if (!snapshot) return;
    await invoke("reveal_path", { path: snapshot.paths.logsDir });
  }

  async function cancelDownload() {
    if (downloadState?.modelId) {
      await invoke("cancel_model_install", { profileId: downloadState.modelId });
      return;
    }
    await invoke("cancel_model_download");
  }

  async function testBackend() {
    if (!config) return;
    error = "";
    status = "";
    probeResult = "";
    testing = true;
    try {
      await persistConfig(false);
      const response = await invoke<{ translatedText: string }>("translate_text", {
        request: {
          text: "Hello",
          sourceLang:
            config.sourceLang === "auto"
              ? modelUsesNllbCodes(selectedModel)
                ? "eng_Latn"
                : "en"
              : config.sourceLang,
          targetLang: config.targetLang,
          modelId: config.modelId,
        },
      });
      status = t("backendOk");
      probeResult = response.translatedText;
      await refresh();
    } catch (err) {
      error = friendlyErrorMessage(err);
    } finally {
      testing = false;
    }
  }

  async function clearLocalHistory() {
    await invoke("clear_history");
    await refresh();
  }

  async function deleteHistoryEntry(id: number) {
    await invoke("delete_history_entry", { id });
    await refresh();
  }

  async function reveal(path: string) {
    await invoke("reveal_path", { path });
  }

  async function revealConfigDir() {
    if (snapshot) await reveal(snapshot.paths.configDir);
  }

  async function revealModelsDir() {
    if (snapshot) await reveal(snapshot.paths.modelsDir);
  }

  function toggleSourceLanguage() {
    targetLanguageOpen = false;
    sourceLanguageOpen = !sourceLanguageOpen;
  }

  function toggleTargetLanguage() {
    sourceLanguageOpen = false;
    targetLanguageOpen = !targetLanguageOpen;
  }

  async function selectLanguage(kind: "source" | "target", code: string) {
    if (!config) return;
    if (kind === "source") {
      config.sourceLang = code;
      detectedSourceLang = null;
      sourceLanguageQuery = "";
      sourceLanguageOpen = false;
    } else {
      config.targetLang = code;
      targetLanguageQuery = "";
      targetLanguageOpen = false;
    }
    pushRecentLang(code);
    if (sourceText.trim()) {
      await translate();
    }
  }

  // Remember the last 5 distinct languages the user picked (excluding auto-detect), most
  // recent first, persisted locally so they surface at the top of the language menus.
  function pushRecentLang(code: string) {
    if (!code || code === "auto") return;
    recentLangs = [code, ...recentLangs.filter((c) => c !== code)].slice(0, 5);
    if (typeof localStorage !== "undefined") {
      localStorage.setItem("waylate-recent-langs", JSON.stringify(recentLangs));
    }
  }

  function recentLanguageOptions(
    list: UiLanguageOption[],
    recent: string[],
    includeAuto: boolean,
  ): UiLanguageOption[] {
    return recent
      .map((code) => list.find((l) => l.code === code))
      .filter((l): l is UiLanguageOption => Boolean(l) && (includeAuto || l!.code !== "auto"));
  }

  function languageSearchText(language: UiLanguageOption, lang: UiLang = uiLang) {
    const localized = displayLanguageName(language.code, [language], lang);
    return [language.code, language.name, localized, ...(languageSearchAliases[language.code] ?? [])]
      .join(" ")
      .toLocaleLowerCase();
  }

  function filteredLanguages(
    list: UiLanguageOption[],
    query: string,
    includeAuto: boolean,
    lang: UiLang = uiLang,
  ) {
    const normalized = query.trim().toLocaleLowerCase();
    const matches = list
      .filter((language) => includeAuto || language.code !== "auto")
      .filter((language) => !normalized || languageSearchText(language, lang).includes(normalized));
    return {
      items: matches.slice(0, 36),
      total: matches.length,
    };
  }

  function normalizedLanguages(model: TranslateModel | undefined | null): UiLanguageOption[] {
    if (!model) return [];
    if ("provider" in model) {
      return model.languages.map((language) => ({ code: language.code, name: language.name }));
    }
    const useNllbCodes = modelUsesNllbCodes(model);
    return model.languages.map((language) => ({
      code: useNllbCodes ? language.nllbCode ?? language.uiCode : language.uiCode,
      name: language.label,
    }));
  }

  function modelProvider(model: TranslateModel | undefined | null): ProviderKind | null {
    if (!model) return null;
    if ("provider" in model) return model.provider;
    if (model.engine === "onnx-encoder-decoder") return "custom";
    if (model.engine === "managed-llama-cpp") return "custom";
    if (model.engine === "open-ai-compatible") return "open-ai-compatible";
    return null;
  }

  function modelUsesNllbCodes(model: TranslateModel | undefined | null) {
    if (!model) return false;
    if ("provider" in model) return false;
    return model.engine === "onnx-encoder-decoder" && model.id.startsWith("nllb-");
  }

  function isLocalProfile(modelId: string) {
    const spec = modelProfiles.find(m => m.id === modelId);
    if (spec) return true; // ONNX and GGUF are both local

    const legacy = snapshot?.catalog.find((item) => item.id === modelId);
    if (legacy?.provider === "custom") {
      return legacy.id !== "custom-local" || config?.customBackendMode === "managed-gguf";
    }
    return false;
  }

  function isModelInstalled(modelId: string) {
    return modelState(modelId) === "installed";
  }

  function modelState(modelId?: string) {
    if (!modelId) return "missing";
    return snapshot?.modelStates.find((item) => item.modelId === modelId)?.status ?? "missing";
  }

  function specModelState(modelId?: string) {
    if (!modelId) return "missing";
    const status = modelStatuses[modelId];
    if (status === "ready") return "installed";
    if (status === "failed") return "partial";
    return "missing";
  }

  function installStateKind(raw: unknown) {
    if (typeof raw === "string") return raw;
    if (raw && typeof raw === "object") {
      const [key] = Object.keys(raw);
      return key ?? "notInstalled";
    }
    return "notInstalled";
  }

  function hasInstalledModelFiles() {
    if (!selectedModel) return false;
    if (!("provider" in selectedModel)) {
      return specModelState(selectedModel.id) === "installed" || isModelInstalled(selectedModel.id);
    }
    if (modelProvider(selectedModel) === "custom" && selectedModel.id !== "custom-local") {
      return isModelInstalled(selectedModel.id);
    }
    if (modelProvider(selectedModel) === "custom" && config?.customBackendMode === "managed-gguf") {
      return Boolean(config.customModelPath);
    }
    return false;
  }

  function modelReadinessSummary(_lang = uiLang, _model = selectedModel, _snap = snapshot) {
    if (!selectedModel) return t("modelNeedsDownload");
    if (modelState(selectedModel.id) === "partial") {
      return t("modelNeedsRetry");
    }
    if (isModelInstalled(selectedModel.id)) {
      return snapshot?.runtime.selectedModelLoaded ? t("modelInstalledWarm") : t("modelInstalledCold");
    }
    return t("modelNeedsDownload");
  }

  // Network providers become selectable translation sources only once the user has
  // saved their key and enabled network access — i.e. driven "by API key", not by install.
  function enabledNetworkProviders(currentSnapshot = snapshot, currentConfig = config) {
    if (!currentSnapshot || !currentConfig?.apiProviderEnabled) return [];
    const byId = (id: string) => currentSnapshot.catalog.find((m) => m.id === id);
    const out: ModelProfile[] = [];
    if (currentSnapshot.hasDeeplKey) { const m = byId("deepl-api"); if (m) out.push(m); }
    if (currentSnapshot.hasGoogleKey) { const m = byId("google-api"); if (m) out.push(m); }
    if (currentSnapshot.hasYandexKey && currentConfig.yandexFolderId?.trim()) {
      const m = byId("yandex-api"); if (m) out.push(m);
    }
    return out;
  }

  function isCustomLocalConfigured(currentConfig = config) {
    if (!currentConfig) return false;
    return currentConfig.customBackendMode === "managed-gguf"
      ? Boolean(currentConfig.customModelPath.trim())
      : Boolean(currentConfig.openaiEndpoint.trim());
  }

  function availableTranslateModels(currentSnapshot = snapshot, currentConfig = config) {
    if (!currentSnapshot) return [];
    const network = enabledNetworkProviders(currentSnapshot, currentConfig);
    const customLocal = currentSnapshot.catalog.find((m) => m.id === "custom-local");
    const customReady = customLocal && isCustomLocalConfigured(currentConfig) ? [customLocal] : [];

    // Prioritize spec models from modelProfiles
    const specModels = modelProfiles.filter((m) => specModelState(m.id) === "installed");
    if (specModels.length) return [...specModels, ...customReady, ...network];

    // Fallback to legacy installed models
    const installed = new Set(currentSnapshot.installedModelIds);
    const legacyCatalog = currentSnapshot.catalog;
    const readyLegacy = legacyCatalog.filter((m) => installed.has(m.id) && m.id !== "custom-local");
    if (readyLegacy.length || customReady.length) return [...readyLegacy, ...customReady, ...network];

    // Nothing installed locally — still expose network providers and the current selection.
    const local: TranslateModel[] = [];
    if (currentConfig) {
      const currentSpec = modelProfiles.find((m) => m.id === currentConfig.modelId);
      if (currentSpec) {
        local.push(currentSpec);
      } else {
        const currentLegacy = legacyCatalog.find((m) => m.id === currentConfig.modelId);
        if (currentLegacy && !network.some((n) => n.id === currentLegacy.id)) local.push(currentLegacy);
      }
    }
    return [...local, ...network];
  }

  function configStateSignature(next: AppConfig) {
    return JSON.stringify(next);
  }

  function scheduleConfigSave() {
    if (typeof window === "undefined") return;
    if (!config) return;
    const nextSignature = configStateSignature(config);
    if (nextSignature === configSignature) {
      window.clearTimeout(configSaveTimer);
      return;
    }
    window.clearTimeout(configSaveTimer);
    configSaveTimer = window.setTimeout(() => {
      void persistConfig(false);
    }, 250);
  }

  async function persistConfig(showSavedStatus: boolean) {
    if (!config) return;
    const nextSignature = configStateSignature(config);
    if (nextSignature === configSignature && !showSavedStatus) return;
    if (configSaveBusy) {
      configSaveQueued = true;
      await new Promise((resolve) => window.setTimeout(resolve, 50));
      await persistConfig(showSavedStatus);
      return;
    }
    configSaveBusy = true;
    error = "";
    try {
      const saved = await invoke<AppConfig>("save_config", { next: config });
      config = saved;
      configSignature = configStateSignature(saved);
      if (snapshot) {
        snapshot = {
          ...snapshot,
          config: structuredClone(saved),
        };
      }
      if (showSavedStatus) {
        status = t("settingsSaved");
      }
    } catch (err) {
      error = String(err);
    } finally {
      configSaveBusy = false;
      if (configSaveQueued) {
        configSaveQueued = false;
        await persistConfig(false);
      }
    }
  }

  function computeAccelMode(
    current = snapshot,
    currentConfig = config,
  ): "gpu" | "cpu-upsell" | "cpu-vulkan" | "gpu-stalled" | null {
    if (!current) return null;
    // Prefer the local translator's device; fall back to any active GGUF runtime.
    const device = current.runtime.onnxDevice ?? current.runtime.selectedDevice;
    if (device && device !== "cpu") return "gpu";
    const vendor = current.runtime.gpuVendor;
    // GPU was enabled but we are still on CPU — the bundle failed to load. Be honest about it
    // instead of showing the same "speed me up" upsell that just restarted into a fallback.
    if (currentConfig?.gpuEnabled && device === "cpu") return "gpu-stalled";
    if (device === "cpu" && vendor === "nvidia") return "cpu-upsell";
    if (device === "cpu" && (vendor === "amd" || vendor === "intel")) return "cpu-vulkan";
    return null;
  }

  function accelGpuName(): string {
    return snapshot?.runtime.gpuName ?? snapshot?.runtime.gpuVendor?.toUpperCase() ?? "GPU";
  }

  // Like t(), but substitutes the detected GPU name into a "{gpu}" placeholder.
  function accelText(key: keyof typeof uiTexts.en, lang: UiLang = uiLang): string {
    return uiTexts[lang][key].replace("{gpu}", accelGpuName());
  }

  // Download the GPU runtime + fp16 model. The backend used to restart the app itself, which
  // looked like a crash (window vanished). Now it just downloads, and we ask the user to
  // restart when it is ready so the change is intentional and visible.
  async function enableGpu() {
    if (gpuBusy) return;
    gpuBusy = true;
    gpuError = "";
    gpuProgress = 0;
    gpuMessage = "";
    gpuReadyRestart = false;
    try {
      await invoke("enable_gpu_acceleration");
      showAccelInfo = false;
      gpuReadyRestart = true;
    } catch (err) {
      gpuError = String(err);
    } finally {
      gpuBusy = false;
    }
  }

  async function restartApp() {
    try {
      await invoke("restart_app");
    } catch (err) {
      error = String(err);
    }
  }

  async function disableGpu() {
    gpuError = "";
    try {
      await invoke("disable_gpu_acceleration");
      await refresh();
      status = t("settingsSaved");
    } catch (err) {
      gpuError = String(err);
    }
  }

  async function enableVulkan() {
    if (gpuBusy) return;
    gpuBusy = true;
    gpuError = "";
    gpuProgress = 0;
    gpuMessage = "";
    gpuReadyRestart = false;
    try {
      await invoke("enable_vulkan_acceleration");
      showAccelInfo = false;
      // No restart needed — llama-server picks the Vulkan binary on next translation.
      await refresh();
    } catch (err) {
      gpuError = String(err);
    } finally {
      gpuBusy = false;
    }
  }

  async function disableVulkan() {
    try {
      await invoke("disable_vulkan_acceleration");
      await refresh();
    } catch (err) {
      gpuError = String(err);
    }
  }

  function applyTheme(theme: string) {
    if (typeof document === "undefined") return;
    document.documentElement.dataset.theme = theme === "dark" ? "dark" : "light";
  }

  function showHelp(key: keyof typeof helpTexts) {
    window.clearTimeout(helpCloseTimer);
    activeHelp = key;
  }

  function scheduleHelpClose() {
    window.clearTimeout(helpCloseTimer);
    helpCloseTimer = window.setTimeout(() => {
      activeHelp = null;
    }, 120);
  }

  function toggleHelp(event: MouseEvent, key: keyof typeof helpTexts) {
    event.stopPropagation();
    window.clearTimeout(helpCloseTimer);
    activeHelp = activeHelp === key ? null : key;
  }

  function formatBytes(bytes?: number) {
    if (!bytes) return "";
    const units = ["B", "KB", "MB", "GB"];
    let value = bytes;
    let unit = 0;
    while (value >= 1024 && unit < units.length - 1) {
      value /= 1024;
      unit += 1;
    }
    return `${value >= 10 || unit === 0 ? value.toFixed(0) : value.toFixed(1)} ${units[unit]}`;
  }

  function modelDownloadSize(model: ModelCatalogEntry) {
    return formatBytes(model.estimatedDownloadBytes);
  }

  function modelAudienceLabel(model: ModelCatalogEntry, lang: UiLang = uiLang) {
    if (model.audience === "beginner") {
      if (lang === "ru") return "Рекомендуемая";
      if (lang === "sk") return "Odporúčané";
      return "Recommended";
    }
    if (model.audience === "high-quality") {
      if (lang === "ru") return "Качественная";
      if (lang === "sk") return "Vyššia kvalita";
      return "High quality";
    }
    if (lang === "ru") return "Для профи";
    if (lang === "sk") return "Pre pokročilých";
    return "Pro";
  }

  function specModelDetail(model: ModelCatalogEntry, lang: UiLang = uiLang) {
    const parts = [modelAudienceLabel(model, lang), model.license];
    if (model.id === "translategemma-4b-gguf") {
      parts.push(lang === "ru" ? "требуется принятие лицензии Gemma" : lang === "sk" ? "vyžaduje prijatie licencie Gemma" : "Gemma license acceptance required");
    }
    const warning = modelRamWarning(model, lang);
    if (warning) parts.push(warning);
    return parts.filter(Boolean).join(" · ");
  }

  function friendlyErrorMessage(err: unknown) {
    const message = String(err);
    if (
      message.includes("Warm local runtime could not translate text")
      || message.includes("Could not start warm local runtime")
      || message.includes("Warm local runtime did not become ready in time")
    ) {
      return t("localRuntimeUnavailable");
    }
    if (message.includes("Could not reach local OpenAI-compatible server") || message.includes("Could not reach OpenAI-compatible server")) {
      if (uiLang === "ru") {
        return "Локальный сервер не отвечает. Запустите сервер (например, llama-server или Ollama) вручную и убедитесь, что адрес в настройках совпадает.";
      }
      if (uiLang === "sk") {
        return "Lokálny server neodpovedá. Spustite server (napr. llama-server alebo Ollama) ručne a skontrolujte adresu v nastaveniach.";
      }
      return "Local server is not responding. Start your server (e.g. llama-server or Ollama) and make sure the endpoint in Settings matches.";
    }
    return message;
  }

  function modelRamWarning(model: ModelCatalogEntry, lang: UiLang = uiLang) {
    const total = snapshot?.environment.totalMemoryBytes;
    if (!total || !model.minRamBytes || model.minRamBytes <= total) return "";
    return uiTexts[lang].modelRamWarning;
  }

  const floresToBcp47: Record<string, string> = {
    eng_Latn: "en",
    rus_Cyrl: "ru",
    zho_Hans: "zh-Hans",
    zho_Hant: "zh-Hant",
    arb_Arab: "ar",
    deu_Latn: "de",
    fra_Latn: "fr",
    spa_Latn: "es",
    por_Latn: "pt",
    ita_Latn: "it",
    pol_Latn: "pl",
    nld_Latn: "nl",
    tur_Latn: "tr",
    jpn_Jpan: "ja",
    kor_Hang: "ko",
    vie_Latn: "vi",
    tha_Thai: "th",
    ind_Latn: "id",
    zsm_Latn: "ms",
    hin_Deva: "hi",
    ben_Beng: "bn",
    ukr_Cyrl: "uk",
    ces_Latn: "cs",
    slk_Latn: "sk",
    ron_Latn: "ro",
    hun_Latn: "hu",
    bul_Cyrl: "bg",
    hrv_Latn: "hr",
    srp_Cyrl: "sr",
    bos_Latn: "bs",
    swe_Latn: "sv",
    dan_Latn: "da",
    fin_Latn: "fi",
    nob_Latn: "nb",
    nno_Latn: "nn",
    ell_Grek: "el",
    heb_Hebr: "he",
    pes_Arab: "fa",
    urd_Arab: "ur",
  };

  function bcp47ForCode(code: string): string {
    if (floresToBcp47[code]) return floresToBcp47[code];
    for (const profile of modelProfiles) {
      const match = profile.languages.find((l) => l.nllbCode === code || l.uiCode === code);
      if (match) return match.uiCode;
    }
    return code.includes("_") ? code.split("_")[0] : code;
  }

  let languageDisplayNamesCache: { lang: UiLang; formatter: Intl.DisplayNames } | null = null;
  function getLanguageFormatter(lang: UiLang): Intl.DisplayNames | null {
    if (typeof Intl === "undefined" || typeof Intl.DisplayNames !== "function") return null;
    if (!languageDisplayNamesCache || languageDisplayNamesCache.lang !== lang) {
      languageDisplayNamesCache = {
        lang,
        formatter: new Intl.DisplayNames([lang], { type: "language" }),
      };
    }
    return languageDisplayNamesCache.formatter;
  }

  function displayLanguageName(
    code: string,
    languageList: UiLanguageOption[] = [
      ...(snapshot?.catalog.flatMap((item) => normalizedLanguages(item)) ?? []),
      ...modelProfiles.flatMap((item) => normalizedLanguages(item)),
    ],
    lang: UiLang = uiLang,
  ) {
    if (code === "auto") return uiTexts[lang].autoDetect;
    const fallback = languageList.find((language) => language.code === code)?.name ?? code;
    const formatter = getLanguageFormatter(lang);
    if (formatter) {
      try {
        const tag = bcp47ForCode(code);
        const formatted = formatter.of(tag);
        if (formatted && formatted.toLowerCase() !== tag.toLowerCase()) {
          return formatted.charAt(0).toLocaleUpperCase(lang) + formatted.slice(1);
        }
      } catch {
        // Non-BCP47 custom NLLB regional codes fall back to catalog label cleanly.
      }
    }
    return fallback;
  }

  function historyLanguageLabel(code: string) {
    return displayLanguageName(code);
  }

  function keyStateHint(hasKey: boolean) {
    return hasKey ? t("savedInSystem") : "";
  }

  function modelPillLabel(lang: UiLang = uiLang, _model = selectedModel, _statuses = modelStatuses, _snap = snapshot) {
    if (!selectedModel) return uiTexts[lang].download;
    if (modelState(selectedModel.id) === "partial") return uiTexts[lang].partialDownload;
    if (isModelInstalled(selectedModel.id) || hasInstalledModelFiles()) return uiTexts[lang].ready;
    return uiTexts[lang].download;
  }

  function modelSummary(model: ModelProfile | ModelCatalogEntry, lang: UiLang = uiLang) {
    const summaries: Record<string, { en: string; ru: string; sk: string }> = {
      "nllb-200-distilled-600m-onnx": {
        en: "Recommended broad-coverage local model. Downloads once and then works offline.",
        ru: "Рекомендуемая модель для старта. Быстрая, сотни языков, работает на процессоре и видеокарте.",
        sk: "Odporúčaný lokálny model so širokým pokrytím. Stiahne sa raz a potom funguje offline.",
      },
      "nllb-200-distilled-1.3b-onnx": {
        en: "Higher-quality NLLB variant. Same 200 languages, better translation but slower and needs ~4 GB RAM.",
        ru: "Та же поддержка 200 языков, но качество выше. Медленнее, нужно ~4 ГБ ОЗУ.",
        sk: "Kvalitnejší variant NLLB. Rovnakých 200 jazykov, lepší preklad, ale pomalší a vyžaduje ~4 GB RAM.",
      },
      "opus-mt-marian-onnx": {
        en: "Lightweight models for specific popular language pairs.",
        ru: "Лёгкие модели для популярных языковых пар.",
        sk: "Odľahčené modely pre konkrétne populárne jazykové páry.",
      },
      "tencent-hy-mt2-1.8b-gguf": {
        en: "Compact high-quality local GGUF translation model. 131 languages.",
        ru: "Компактная GGUF-модель высокого качества. 131 язык.",
        sk: "Kompaktný lokálny GGUF model vysokej kvality. 131 jazykov.",
      },
      "translategemma-4b-gguf": {
        en: "High-quality model for machines with 8 GB+ RAM.",
        ru: "Качественная GGUF-модель от Google для мощных ПК (нужно ~8 ГБ ОЗУ).",
        sk: "Kvalitný model pre počítače s 8 GB+ RAM.",
      },
      "milmmt-46-1b-gguf": {
        en: "Small multilingual translation model. Needs GGUF conversion before download is enabled.",
        ru: "Небольшая многоязычная GGUF-модель, включая словацкий.",
        sk: "Malý viacjazykový prekladový model vrátane slovenčiny.",
      },
      "deepl-api": {
        en: "Network translation provider. Disabled by default; needs your own API key.",
        ru: "Облачный переводчик DeepL. Отключён по умолчанию — нужен собственный API-ключ.",
        sk: "Sieťový poskytovateľ prekladu. Predvolene vypnutý; vyžaduje vlastný API kľúč.",
      },
      "google-api": {
        en: "Network translation provider. Disabled by default; needs your own API key.",
        ru: "Google Cloud Translate. Отключён по умолчанию — нужен собственный API-ключ.",
        sk: "Sieťový poskytovateľ prekladu. Predvolene vypnutý; vyžaduje vlastný API kľúč.",
      },
      "yandex-api": {
        en: "Network translation provider. Disabled by default; needs your own API key and folder ID.",
        ru: "Yandex Cloud Translate. Отключён по умолчанию — нужен API-ключ и ID папки.",
        sk: "Sieťový poskytovateľ prekladu. Predvolene vypnutý; vyžaduje API kľúč a ID priečinka.",
      },
      "custom-local": {
        en: "Advanced profile for your own GGUF model or OpenAI-compatible local endpoint.",
        ru: "Расширенный профиль: своя GGUF-модель или OpenAI-совместимый локальный сервер.",
        sk: "Pokročilý profil pre vlastný GGUF model alebo lokálny OpenAI-kompatibilný endpoint.",
      },
    };
    return summaries[model.id]?.[lang] ?? model.description;
  }

</script>

<svelte:head>
  <title>Waylate</title>
</svelte:head>

<svelte:window on:keydown={(event) => {
  if (event.key === "Escape") {
    showAccelInfo = false;
    sourceLanguageOpen = false;
    targetLanguageOpen = false;
    activeHelp = null;
  }
}} />

<main class="shell">
  <aside class="rail">
    <button class="mark" title={t("translate")} aria-label={t("translate")} on:click={() => (tab = "translate")}>W</button>
    <nav aria-label={t("viewsLabel")}>
      <button class:active={tab === "translate"} title={t("translate")} aria-label={t("translate")} on:click={() => (tab = "translate")}>
        <Languages size={14} />
      </button>
      <button class:active={tab === "settings"} title={t("settings")} aria-label={t("settings")} on:click={() => (tab = "settings")}>
        <Settings size={14} />
      </button>
      <button class:active={tab === "history"} title={t("history")} aria-label={t("history")} on:click={() => (tab = "history")}>
        <History size={14} />
      </button>
      {#if config?.dictionaryEnabled}
        <button class:active={tab === "vocabulary"} title={t("vocabulary")} aria-label={t("vocabulary")} on:click={openVocabulary}>
          <BookOpen size={14} />
        </button>
      {/if}
    </nav>
  </aside>

  <section class="workspace">
    {#if config && snapshot}
      {#if tab === "translate"}
        <section class="translate-view">
          <section class="toolbar" aria-label={t("translationOptionsLabel")}>
            <label>
              <span class="visually-hidden">{t("model")}</span>
              {#if selectableModels.length}
                <select value={config.modelId} on:change={(event) => changeModel(event.currentTarget.value)}>
                  {#if networkSelectableModels.length}
                    <optgroup label={t("localModelsGroup")}>
                      {#each localSelectableModels as model}
                        <option value={model.id}>{model.name}</option>
                      {/each}
                    </optgroup>
                    <optgroup label={t("onlineProvidersGroup")}>
                      {#each networkSelectableModels as model}
                        <option value={model.id}>{model.name}</option>
                      {/each}
                    </optgroup>
                  {:else}
                    {#each selectableModels as model}
                      <option value={model.id}>{model.name}</option>
                    {/each}
                  {/if}
                </select>
              {:else}
                <select disabled>
                  <option>{t("noModelsInstalled")}</option>
                </select>
              {/if}
            </label>
            <label class="combo-label">
              <span class="visually-hidden">{t("from")}</span>
              <div class="combo">
                <button type="button" class="combo-button" on:click={toggleSourceLanguage}>
                  <span>
                    {languageLabel(config.sourceLang)}{config.sourceLang === "auto" && detectedSourceLang ? ` · ${languageLabel(detectedSourceLang)}` : ""}
                  </span>
                  <ChevronDown size={14} />
                </button>
                {#if sourceLanguageOpen}
                  <div class="combo-menu">
                    <input bind:value={sourceLanguageQuery} placeholder={t("searchLanguage")} />
                    <div class="combo-options">
                      {#if !sourceLanguageQuery.trim() && recentSourceLanguages.length}
                        <span class="combo-group">{t("recentLanguages")}</span>
                        {#each recentSourceLanguages as language}
                          <button type="button" class:active={language.code === config.sourceLang} on:click={() => selectLanguage("source", language.code)}>
                            <span>{languageLabel(language.code)}</span>
                          </button>
                        {/each}
                        <span class="combo-divider"></span>
                      {/if}
                      {#each sourceFilterResult.items as language}
                        <button type="button" class:active={language.code === config.sourceLang} on:click={() => selectLanguage("source", language.code)}>
                          <span>{languageLabel(language.code)}</span>
                        </button>
                      {/each}
                      {#if sourceFilterResult.total > sourceFilterResult.items.length}
                        <span class="combo-hint">{t("moreLanguagesHint").replace("{count}", String(sourceFilterResult.total))}</span>
                      {/if}
                    </div>
                  </div>
                {/if}
              </div>
            </label>
            <button class="icon" title={t("swapLanguages")} on:click={swapLanguages} disabled={config.sourceLang === "auto" && !detectedSourceLang}>
              <Repeat2 size={15} />
            </button>
            <label class="combo-label">
              <span class="visually-hidden">{t("to")}</span>
              <div class="combo combo-target">
                <button type="button" class="combo-button" on:click={toggleTargetLanguage}>
                  <span>{languageLabel(config.targetLang)}</span>
                  <ChevronDown size={14} />
                </button>
                {#if targetLanguageOpen}
                  <div class="combo-menu">
                    <input bind:value={targetLanguageQuery} placeholder={t("searchLanguage")} />
                    <div class="combo-options">
                      {#if !targetLanguageQuery.trim() && recentTargetLanguages.length}
                        <span class="combo-group">{t("recentLanguages")}</span>
                        {#each recentTargetLanguages as language}
                          <button type="button" class:active={language.code === config.targetLang} on:click={() => selectLanguage("target", language.code)}>
                            <span>{languageLabel(language.code)}</span>
                          </button>
                        {/each}
                        <span class="combo-divider"></span>
                      {/if}
                      {#each targetFilterResult.items as language}
                        <button type="button" class:active={language.code === config.targetLang} on:click={() => selectLanguage("target", language.code)}>
                          <span>{languageLabel(language.code)}</span>
                        </button>
                      {/each}
                      {#if targetFilterResult.total > targetFilterResult.items.length}
                        <span class="combo-hint">{t("moreLanguagesHint").replace("{count}", String(targetFilterResult.total))}</span>
                      {/if}
                    </div>
                  </div>
                {/if}
              </div>
            </label>
            <button class="primary run" on:click={translate} disabled={!canTranslateNow}>
              <span class:spin={translating}><RefreshCw size={15} /></span>
              <span class="run-label">{t("translate")}</span>
            </button>
            <button class="icon" title={t("unloadModel")} aria-label={t("unloadModel")} on:click={unloadModels} disabled={unloadingModels}>
              <Power size={15} />
            </button>
            <div class="zoom-controls" aria-label={t("zoomLabel")}>
              <button class="icon small" title={t("zoomOut")} aria-label={t("zoomOut")} on:click={() => setUiScale(uiScale - 0.1)}><ZoomOut size={13} /></button>
              <button class="zoom-value" title={t("zoomReset")} on:click={() => setUiScale(1)}>{Math.round(uiScale * 100)}%</button>
              <button class="icon small" title={t("zoomIn")} aria-label={t("zoomIn")} on:click={() => setUiScale(uiScale + 0.1)}><ZoomIn size={13} /></button>
            </div>
            {#if error}<p class="toolbar-error error-note" role="alert">{error}</p>{/if}
          </section>

          <section class="translate-grid">
            <div class="pane">
              <textarea
                aria-label={t("source")}
                bind:value={sourceText}
                spellcheck="false"
                placeholder={t("sourcePlaceholder")}
                on:input={() => scheduleAutoTranslate(false)}
                on:paste={() => scheduleAutoTranslate(true)}
                on:keydown={(event) => {
                  if ((event.ctrlKey || event.metaKey) && event.key === "Enter") {
                    event.preventDefault();
                    void translate();
                  }
                }}
              ></textarea>
              <div class="pane-actions">
                <button class="icon small" title={t("readSelection")} aria-label={t("readSelection")} on:click={pasteSelection}>
                  <Languages size={13} />
                </button>
                <button class="icon small" title={t("pasteClipboard")} aria-label={t("pasteClipboard")} on:click={pasteClipboard}>
                  <Clipboard size={13} />
                </button>
              </div>
            </div>
            <div class="pane">
              <textarea aria-label={t("translation")} bind:value={translatedText} spellcheck="false" readonly placeholder={t("translationPlaceholder")}></textarea>
              <div class="pane-actions end">
                <button class="icon small" title={t("copyTranslation")} aria-label={t("copyTranslation")} on:click={copyTranslation} disabled={!translatedText.trim()}>
                  <Copy size={13} />
                </button>
              </div>
            </div>
          </section>

          {#if config.assistantEnabled}
            <details class="dictionary-panel ai-panel">
              <summary><strong>{t("aiTitle")}</strong> <span class="muted" title={config.assistantModel}>{config.assistantName ? `${config.assistantName} · ${config.assistantModel}` : config.assistantModel}</span></summary>
              <div class="ai-model-row">
                <label><span>{t("aiModel")}</span>
                  {#if aiModels.length}
                    <select value={config.assistantModel} on:change={selectAiModel}>
                      {#if !aiModels.includes(config.assistantModel)}<option value={config.assistantModel}>{config.assistantModel}</option>{/if}
                      {#each aiModels as modelId}<option value={modelId}>{modelId}</option>{/each}
                    </select>
                  {:else}
                    <span class="ai-selected-model" title={config.assistantModel}>{config.assistantModel || "—"}</span>
                  {/if}
                </label>
                <button type="button" disabled={aiModelLoading} on:click={fetchAiModels}>{t("aiFindModels")}</button>
              </div>
              {#if aiChatErrors[aiContextKey]}
                <p role="alert" class="inline-note error-note">{aiChatErrors[aiContextKey]}</p>
              {/if}
              {#each visibleAiTurns as turn, i}
                <div class="ai-answer">
                  {#if turn.question}<p class="ai-user-question">{turn.question}</p>{/if}
                  <strong>{i === 0 && !turn.question ? t("aiAutoExplain") : t("aiAnswer")}</strong>
                  <p>{turn.answer}</p>
                  {#if turn.truncated}<p class="inline-note" role="status">{t("aiAnswerTruncated")}</p>{/if}
                  {#if turn.reasoning}
                    <details class="ai-reasoning">
                      <summary>{t("aiReasoningDetails")}</summary>
                      <p>{turn.reasoning}</p>
                    </details>
                  {/if}
                </div>
              {/each}
              <div class="ai-composer">
                <label class="ai-question-label">
                  <span>{t("aiQuestion")}</span>
                  <textarea rows="2" maxlength="4000" bind:value={aiQuestion} placeholder={t("aiQuestionHint")}></textarea>
                </label>
                <div class="ai-composer-bottom">
                  <span class="muted">{t("aiContextHint")}</span>
                  <button type="button" class="primary"
                    disabled={Boolean(aiPending[aiContextKey]) || (config.assistantProvider === "api" && !config.assistantModel.trim()) || (!aiQuestion.trim() && (!sourceText.trim() || visibleAiTurns.length > 0))}
                    on:click={askAi}>
                    {aiPending[aiContextKey] ? t("aiSending") : !aiQuestion.trim() && visibleAiTurns.length === 0 ? t("aiExplain") : t("aiSend")}
                  </button>
                </div>
              </div>
            </details>
          {/if}

          {#if config.dictionaryEnabled && singleWord}
            <section class="dictionary-panel" aria-label={t("wordDetails")}>
              <header class="dictionary-head">
                <div class="dictionary-title">
                  <strong>{singleWord}</strong>
                  {#if wordStatus}
                    <span class="word-status" aria-live="polite">
                      {wordStatus.seenCount > 0 ? t("wordSeen").replace("{count}", String(wordStatus.seenCount)) : t("wordFirst")}
                    </span>
                  {/if}
                </div>
                <button type="button" class="word-save" disabled={!translatedText.trim() || dictionaryTranslatedKey !== translationWordKey} on:click={toggleSavedWord}>
                  {#if dictionaryResult?.saved ?? wordStatus?.saved}
                    <BookmarkCheck size={15} /> {t("removeSavedWord")}
                  {:else}
                    <Bookmark size={15} /> {t("saveWord")}
                  {/if}
                </button>
              </header>
              {#if dictionaryLoading}
                <p class="dictionary-message" role="status">{t("dictionaryLoading")}</p>
              {:else if dictionaryError}
                <p class="dictionary-message" role="status">{dictionaryError}</p>
              {:else if dictionaryResult}
                {#if dictionaryResult.meanings.length}
                  <div class="dictionary-meanings">
                    {#if dictionaryResult.pronunciations.length}
                      <p class="dictionary-pronunciation">{dictionaryResult.pronunciations.join(" · ")} · {dictionaryResult.language}</p>
                    {:else}
                      <p class="dictionary-pronunciation">{dictionaryResult.language}</p>
                    {/if}
                    {#each dictionaryResult.meanings as meaning, i}
                      <div class="dictionary-meaning">
                        <p><strong>{i + 1}.</strong> <em>{meaning.partOfSpeech}</em> {meaning.definition}</p>
                        {#if meaning.translations.length}
                          <p class="meaning-extras"><strong>{t("wordTranslations")}:</strong> {meaning.translations.join(", ")}</p>
                        {/if}
                        {#each meaning.examples as example}
                          <p class="meaning-example">{example}</p>
                        {/each}
                        {#if meaning.synonyms.length}
                          <p class="meaning-extras"><strong>{t("wordSynonyms")}:</strong> {meaning.synonyms.join(", ")}</p>
                        {/if}
                      </div>
                    {/each}
                  </div>
                {:else}
                  <p class="dictionary-message">{t("dictionaryEmpty")}</p>
                {/if}
              {/if}
              <div class="dictionary-attribution">
                <a href="https://freedictionaryapi.com/" target="_blank" rel="noopener noreferrer">FreeDictionaryAPI.com</a>
                <span>·</span>
                {#if dictionaryResult?.sourceUrl}
                  <a href={dictionaryResult.sourceUrl} target="_blank" rel="noopener noreferrer">Wiktionary (CC BY-SA)</a>
                {:else}
                  <span>Wiktionary (CC BY-SA)</span>
                {/if}
              </div>
            </section>
          {/if}

          {#if gpuReadyRestart || accelMode}
          <section class="translate-footer">
            {#if accelMode}
              <div class="footer-bar" class:minimal={footerCollapsed}>
                <button type="button" class="icon small footer-toggle" class:open={!footerCollapsed} title={t("footerToggle")} aria-label={t("footerToggle")} on:click={toggleFooter}>
                  <ChevronDown size={14} />
                </button>
              </div>
            {/if}
            {#if gpuReadyRestart}
              <aside class="accel-banner fast">
                <Zap size={15} />
                <span class="accel-message">{t("accelReadyRestart")}</span>
                <button type="button" class="accel-cta" on:click={restartApp}>{t("accelRestartNow")}</button>
              </aside>
            {/if}
            {#if !footerCollapsed}
              {#if accelMode === "gpu"}
                <aside class="accel-banner fast">
                  <Zap size={15} />
                  <span class="accel-message">{t("accelOnGpu")}</span>
                  <button type="button" class="accel-cta" on:click={snapshot?.runtime.gpuVendor === "amd" || snapshot?.runtime.gpuVendor === "intel" ? disableVulkan : disableGpu}>{t("accelDisable")}</button>
                </aside>
              {:else if accelMode === "gpu-stalled"}
                <aside class="accel-banner">
                  <Cpu size={15} />
                  <div class="accel-message">
                    <strong>{t("accelStalledTitle")}</strong>
                    <span>{t("accelStalledBody")}</span>
                  </div>
                  <button type="button" class="accel-cta" on:click={disableGpu}>{t("accelDisable")}</button>
                </aside>
              {:else if accelMode === "cpu-upsell"}
                <aside class="accel-banner">
                  <Cpu size={15} />
                  <div class="accel-message">
                    <strong>{t("accelOnCpuTitle")}</strong>
                    <span>{accelText("accelOnCpuBodyGpu", uiLang)}</span>
                  </div>
                  <button type="button" class="accel-cta" on:click={() => (showAccelInfo = true)}>{t("accelLearnMore")}</button>
                </aside>
              {:else if accelMode === "cpu-vulkan"}
                <aside class="accel-banner">
                  <Cpu size={15} />
                  <div class="accel-message">
                    <strong>{t("accelOnCpuTitle")}</strong>
                    <span>{accelText("accelOnCpuBodyGpu", uiLang)}</span>
                  </div>
                  <button type="button" class="accel-cta" on:click={() => (showAccelInfo = true)}>{t("accelLearnMore")}</button>
                </aside>
              {/if}
            {/if}
          </section>
          {/if}
        </section>
      {:else if tab === "settings"}
        <section class="settings-grid">
          <div class="group">
            <div class="group-head">
              <h2>{t("defaultModel")}</h2>
            </div>
            <p class="muted">{t("defaultModelHint")}</p>
            {#if selectableModels.length}
              <select value={config.modelId} on:change={(event) => changeModel(event.currentTarget.value)}>
                {#if networkSelectableModels.length}
                  <optgroup label={t("localModelsGroup")}>
                    {#each localSelectableModels as model}
                      <option value={model.id}>{model.name}</option>
                    {/each}
                  </optgroup>
                  <optgroup label={t("onlineProvidersGroup")}>
                    {#each networkSelectableModels as model}
                      <option value={model.id}>{model.name}</option>
                    {/each}
                  </optgroup>
                {:else}
                  {#each selectableModels as model}
                    <option value={model.id}>{model.name}</option>
                  {/each}
                {/if}
              </select>
            {:else}
              <select disabled>
                <option>{t("noModelsInstalled")}</option>
              </select>
            {/if}
            <div class="group-head">
              <h2>{t("localModel")}</h2>
              <span class="pill" class:ok={localModelReady}><CheckCircle2 size={13} /> {modelPillLabel(uiLang)}</span>
            </div>
            <p class="muted">{modelReadinessSummary(uiLang)}</p>
            {#if snapshot}
              {@const device = snapshot.runtime.onnxDevice ?? snapshot.runtime.selectedDevice}
              {#if device}
                <p class="running-on-line">{device !== "cpu" ? accelText("runningSummaryGpu", uiLang) : t("runningSummaryCpu")}</p>
              {/if}
            {/if}
            <h3>{t("builtInModels")}</h3>
            <div class="model-manager">
              {#if curatedModels.length}
              {#each curatedModels as model}
                <article class:active={config.modelId === model.id} class="model-card">
                  <div class="model-card-head">
                    <strong>{model.name}</strong>
                    <span>{modelDownloadSize(model)}</span>
                  </div>
                  <p>{modelSummary(model, uiLang)}</p>
                  <p class="detail">{specModelDetail(model, uiLang)}</p>
                  <dl>
                    <div><dt>{t("size")}</dt><dd>{modelDownloadSize(model)}</dd></div>
                    <div><dt>{t("languages")}</dt><dd>{model.actualLanguageCount ?? model.languages.length}</dd></div>
                    <div><dt>{t("modelDetails")}</dt><dd>{modelAudienceLabel(model, uiLang)}</dd></div>
                  </dl>
                  {#if modelRamWarning(model, uiLang)}
                    <p class="inline-note">{modelRamWarning(model, uiLang)}</p>
                  {/if}
                  {#if downloadState?.modelId === model.id && downloadState.status !== "done" && downloadState.status !== "cancelled"}
                    <div class="download-progress">
                      <div class="progress-meta">
                        <span>{downloadState.status === "verifying" ? t("verifyingDownload") : downloadState.status === "preparing" ? downloadState.message : t("downloading")}: {formatBytes(downloadState.totalBytes ? Math.min(downloadState.downloadedBytes, downloadState.totalBytes) : downloadState.downloadedBytes)}{downloadState.totalBytes ? ` / ${formatBytes(downloadState.totalBytes)}` : ""}</span>
                        <span>{Math.round(downloadState.progress * 100)}%</span>
                      </div>
                      <progress max="1" value={downloadState.progress}></progress>
                      <button on:click={cancelDownload}>{t("cancel")}</button>
                    </div>
                  {:else if specModelState(model.id) === "installed"}
                    <div class="model-card-actions">
                      <button class="primary" on:click={() => reinstallModel(model.id)} disabled={downloading || testing || translating}>
                        <RefreshCw size={16} /> {t("reinstall")}
                      </button>
                      <button on:click={() => removeModel(model.id)} disabled={downloading || testing || translating}>
                        <Trash2 size={16} /> {t("deleteModel")}
                      </button>
                    </div>
                  {:else if specModelState(model.id) === "partial"}
                    <div class="model-card-actions">
                      <button class="primary" on:click={() => downloadModel(model.id)} disabled={downloading || testing || translating}>
                        <Download size={16} /> {t("partialDownload")}
                      </button>
                      <button on:click={() => removeModel(model.id)} disabled={downloading || testing || translating}>
                        <Trash2 size={16} /> {t("deleteModel")}
                      </button>
                    </div>
                  {:else if !model.downloadable}
                    <button disabled>
                      {t("comingSoon")}
                    </button>
                  {:else}
                    <button class="primary" on:click={() => downloadModel(model.id)} disabled={downloading || testing || translating}>
                      <Download size={16} /> {downloadState?.modelId === model.id && error ? t("retry") : t("download")}
                    </button>
                  {/if}
                </article>
              {/each}
              {/if}
            </div>
            <label>
              <span>{t("modelMemory")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "localModelPolicy")} on:mouseenter={() => showHelp("localModelPolicy")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "localModelPolicy"}<span class="help-popover">{help("localModelPolicy")}</span>{/if}</button></span>
              <select bind:value={config.localModelPolicy}>
                <option value="balanced">{t("balanced")}</option>
                <option value="fast">{t("fast")}</option>
                <option value="memory-saver">{t("memorySaver")}</option>
              </select>
            </label>
            <label>
              <span>{t("idleTimeout")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "localModelIdleTimeout")} on:mouseenter={() => showHelp("localModelIdleTimeout")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "localModelIdleTimeout"}<span class="help-popover">{help("localModelIdleTimeout")}</span>{/if}</button></span>
              <div class="range-row">
                <input type="range" min="60" max="3600" step="60" bind:value={config.localModelIdleTimeoutSecs} />
                <span class="range-value">{Math.max(1, Math.round(config.localModelIdleTimeoutSecs / 60))} {t("minutesShort")}</span>
              </div>
            </label>
            <div class="settings-actions">
              <button on:click={testBackend} disabled={testing || downloading || translating || !hasInstalledModelFiles()}><span class:spin={testing}><RefreshCw size={16} /></span> {t("runtimeProbe")}</button>
              <button on:click={revealModelsDir}><FolderOpen size={16} /> {t("openModelFolder")}</button>
              <button on:click={revealConfigDir}><FolderOpen size={16} /> {t("openConfigFolder")}</button>
              <button on:click={revealLogsDir}><FolderOpen size={16} /> {t("openLogsFolder")}</button>
            </div>
            {#if probeResult}
              <div class="probe-result">
                <strong>{t("sampleTranslation")}</strong>
                <p>{probeResult}</p>
              </div>
            {:else if status || error}
              <p class:error-note={Boolean(error)} class="inline-note">{error || status}</p>
            {/if}
            <details class="diagnostics-card">
              <summary>{t("diagnostics")}</summary>
              <dl class="device-info">
                {#if snapshot.runtime.onnxDevice}
                  <div>
                    <dt>{t("onnxDeviceLabel")}</dt>
                    <dd class:device-gpu={snapshot.runtime.onnxDevice !== "cpu"}>{snapshot.runtime.onnxDevice.toUpperCase()}</dd>
                  </div>
                {/if}
                {#if snapshot.runtime.selectedDevice}
                  <div>
                    <dt>{t("ggufDeviceLabel")}</dt>
                    <dd class:device-gpu={snapshot.runtime.selectedDevice !== "cpu"}>{snapshot.runtime.selectedDevice.toUpperCase()}</dd>
                  </div>
                {/if}
                {#if !snapshot.runtime.onnxDevice && !snapshot.runtime.selectedDevice}
                  <div><dt>{t("device")}</dt><dd>{t("modelNotLoadedYet")}</dd></div>
                {/if}
                {#if snapshot.runtime.gpuName}
                  <div>
                    <dt>{t("graphicsCardLabel")}</dt>
                    <dd>{snapshot.runtime.gpuName}</dd>
                  </div>
                {/if}
              </dl>
              <div class="settings-actions">
                <button on:click={() => loadRuntimeLog("llama-server.log")} disabled={runtimeLogLoading}>llama-server.log</button>
              </div>
              <strong>{t("recentLog")}: {runtimeLogName}</strong>
              <pre class="runtime-log">{runtimeLogText || t("noRuntimeLog")}</pre>
            </details>
            <details>
              <summary>{t("advancedLocalBackend")}</summary>
              <label>
                <span>{t("customBackendMode")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "customBackendMode")} on:mouseenter={() => showHelp("customBackendMode")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "customBackendMode"}<span class="help-popover">{help("customBackendMode")}</span>{/if}</button></span>
                <select bind:value={config.customBackendMode}>
                  <option value="external-openai">{t("externalOpenAi")}</option>
                  <option value="managed-gguf">{t("managedGguf")}</option>
                </select>
              </label>
              {#if config.customBackendMode === "external-openai"}
                <p class="muted custom-local-hint">{t("customLocalHint")}</p>
                <label>
                  <span>{t("openaiEndpoint")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "openaiEndpoint")} on:mouseenter={() => showHelp("openaiEndpoint")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "openaiEndpoint"}<span class="help-popover">{help("openaiEndpoint")}</span>{/if}</button></span>
                  <input bind:value={config.openaiEndpoint} placeholder="http://127.0.0.1:8080/v1/chat/completions" />
                </label>
                <label>
                  <span>{t("modelName")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "openaiModel")} on:mouseenter={() => showHelp("openaiModel")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "openaiModel"}<span class="help-popover">{help("openaiModel")}</span>{/if}</button></span>
                  <input bind:value={config.openaiModel} placeholder={t("placeholderLocalModel")} />
                </label>
              {:else}
                <label>
                  <span>{t("customModelPath")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "customModelPath")} on:mouseenter={() => showHelp("customModelPath")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "customModelPath"}<span class="help-popover">{help("customModelPath")}</span>{/if}</button></span>
                  <input bind:value={config.customModelPath} placeholder="/path/to/model.gguf" />
                </label>
                <label>
                  <span>{t("llamaServerPath")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "localLlamaServerPath")} on:mouseenter={() => showHelp("localLlamaServerPath")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "localLlamaServerPath"}<span class="help-popover">{help("localLlamaServerPath")}</span>{/if}</button></span>
                  <input bind:value={config.localLlamaServerPath} placeholder="llama-server" />
                </label>
                <label>
                  <span>{t("promptStyle")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "localPromptStyle")} on:mouseenter={() => showHelp("localPromptStyle")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "localPromptStyle"}<span class="help-popover">{help("localPromptStyle")}</span>{/if}</button></span>
                  <select bind:value={config.localPromptStyle}>
                    <option value="chat">{t("chatStyle")}</option>
                    <option value="completion">{t("completionStyle")}</option>
                  </select>
                </label>
                <label>
                  <span>{t("contextSize")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "localContextSize")} on:mouseenter={() => showHelp("localContextSize")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "localContextSize"}<span class="help-popover">{help("localContextSize")}</span>{/if}</button></span>
                  <input bind:value={config.localContextSize} type="number" min="512" step="256" />
                </label>
                <label>
                  <span>{t("promptTemplate")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "localPromptTemplate")} on:mouseenter={() => showHelp("localPromptTemplate")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "localPromptTemplate"}<span class="help-popover">{help("localPromptTemplate")}</span>{/if}</button></span>
                  <textarea class="prompt-template" bind:value={config.localPromptTemplate} rows="4"></textarea>
                </label>
              {/if}
            </details>
          </div>

          <div class="settings-side">
          <div class="group ai-settings">
            <div class="group-head"><h2>{t("aiTitle")}</h2></div>
            <label class="toggle-row"><input type="checkbox" bind:checked={config.assistantEnabled} /><span>{t("aiEnabled")}</span></label>
            {#if config.assistantEnabled}
              <label><span>{t("aiBackend")}</span>
                <select value={config.assistantProvider} on:change={selectAiBackend}>
                  <option value="opencode">{t("aiBackendOpencode")}</option>
                  <option value="agy">{t("aiBackendAgy")}</option>
                  <option value="api">{t("aiBackendApi")}</option>
                </select>
              </label>
              <p class="muted">{t(config.assistantProvider === "opencode" ? "aiOpencodeHint" : config.assistantProvider === "agy" ? "aiAgyHint" : "aiApiHint")}</p>
              <label><span>{t("aiProvider")}</span><input bind:value={config.assistantName} maxlength="100" /></label>
              {#if config.assistantProvider === "api"}
              <label><span>{t("aiBaseUrl")}</span><input type="url" bind:value={config.assistantBaseUrl} spellcheck="false" on:input={() => { aiModels = []; aiManualModelEntry = true; aiTestStatus = ""; }} /></label>
              {/if}
              {#if aiModels.length}
                <label><span>{t("aiChooseModel")}</span>
                  <select class="ai-model-picker" value={aiManualModelEntry ? "__manual__" : config.assistantModel} on:change={selectAiModel}>
                    {#each aiModels as modelId}
                      <option value={modelId}>{modelId}</option>
                    {/each}
                    <option value="__manual__">{t("aiManualModel")}</option>
                  </select>
                </label>
              {/if}
              {#if aiManualModelEntry || !aiModels.length}
                <label><span>{t("aiModel")}</span><input bind:value={config.assistantModel} maxlength="256" spellcheck="false" /></label>
              {/if}
              {#if config.assistantProvider === "api"}
              <label><span>{t("aiReasoningEffort")}</span>
                <select bind:value={config.assistantReasoningEffort}>
                  <option value="default">{t("aiReasoningDefault")}</option>
                  <option value="none">{t("aiReasoningNone")}</option>
                  <option value="minimal">{t("aiReasoningMinimal")}</option>
                  <option value="low">{t("aiReasoningLow")}</option>
                  <option value="medium">{t("aiReasoningMedium")}</option>
                  <option value="high">{t("aiReasoningHigh")}</option>
                  <option value="xhigh">{t("aiReasoningXhigh")}</option>
                </select>
              </label>
              <p class="muted">{t("aiReasoningHint")}</p>
              {/if}
              <label><span>{t("aiTimeout")}</span><input type="number" min="1" max="300" bind:value={config.assistantTimeoutSecs} /></label>
              <div class="settings-actions">
                <button type="button" on:click={fetchAiModels} disabled={aiModelLoading}>{t("aiFindModels")}</button>
                <button type="button" on:click={testAiConnection} disabled={aiModelLoading || (config.assistantProvider === "api" && !config.assistantModel.trim())}>{t("aiTestModel")}</button>
              </div>
              {#if aiTestStatus}<p role="status" class="inline-note">{aiTestStatus}</p>{/if}
              {#if config.assistantProvider === "api"}
              <label><span>{t("aiKey")}</span><input type="password" bind:value={aiKey} autocomplete="off" /></label>
              {#if snapshot}<small class="field-hint">{keyStateHint(snapshot.hasAiKey)}</small>{/if}
              <div class="settings-actions">
                <button type="button" on:click={() => saveKey("ai-assistant", aiKey)} disabled={!aiKey.trim()}>{t("aiSaveKey")}</button>
                <button type="button" on:click={() => clearKey("ai-assistant")}>{t("aiClearKey")}</button>
              </div>
              {/if}
              <label><span>{t("aiPrompt")}</span><textarea class="prompt-template" rows="4" bind:value={config.assistantSystemPrompt}></textarea></label>
              <button type="button" on:click={resetAiPrompt}>{t("aiResetPrompt")}</button>
              <p class="muted">{t("aiNotice")}</p>
              <p class="muted">{t("aiScreenshotHint")}</p>
            {/if}
          </div>
          <div class="group">
            <h2>{t("privacyApis")}</h2>
            <label>
              <span>{t("interfaceLanguage")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "uiLanguage")} on:mouseenter={() => showHelp("uiLanguage")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "uiLanguage"}<span class="help-popover">{help("uiLanguage")}</span>{/if}</button></span>
              <select bind:value={config.uiLanguage}>
                <option value="en">English</option>
                <option value="ru">Русский</option>
                <option value="sk">Slovenčina</option>
              </select>
            </label>
            <label>
              <span>{t("theme")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "theme")} on:mouseenter={() => showHelp("theme")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "theme"}<span class="help-popover">{help("theme")}</span>{/if}</button></span>
              <select bind:value={config.theme}>
                <option value="light">{t("light")}</option>
                <option value="dark">{t("dark")}</option>
              </select>
            </label>
            <label class="check">
              <input type="checkbox" bind:checked={config.historyEnabled} />
              <span>{t("saveHistory")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "history")} on:mouseenter={() => showHelp("history")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "history"}<span class="help-popover">{help("history")}</span>{/if}</button></span>
            </label>
            <label class="check">
              <input type="checkbox" bind:checked={config.dictionaryEnabled} />
              <span>{t("enableDictionary")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "dictionary")} on:mouseenter={() => showHelp("dictionary")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "dictionary"}<span class="help-popover">{help("dictionary")}</span>{/if}</button></span>
            </label>
            <label class="check">
              <input type="checkbox" bind:checked={config.autostart} />
              <span>{t("autostart")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "autostart")} on:mouseenter={() => showHelp("autostart")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "autostart"}<span class="help-popover">{help("autostart")}</span>{/if}</button></span>
            </label>
            <label class="check">
              <input type="checkbox" bind:checked={config.apiProviderEnabled} />
              <span>{t("networkApis")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "networkApis")} on:mouseenter={() => showHelp("networkApis")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "networkApis"}<span class="help-popover">{help("networkApis")}</span>{/if}</button></span>
            </label>
            <p class="muted">{t("apiKeysNote")}</p>
            <p class="muted">{t("apiKeysActivationNote")}</p>
            <p class="muted">{t("apiKeysStorageNote")}</p>
            <label>
              <span>{t("deeplKey")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "deeplKey")} on:mouseenter={() => showHelp("deeplKey")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "deeplKey"}<span class="help-popover">{help("deeplKey")}</span>{/if}</button></span>
              <div class="inline">
                <input bind:value={deeplKey} type="password" placeholder={t("storedSecret")} />
                <button class="primary" on:click={() => saveKey("deepl", deeplKey)} disabled={!deeplKey.trim()} title={t("keySave")} aria-label={t("keySave")}><Save size={15} /></button>
                <button on:click={() => clearKey("deepl")} title={t("deleteKey")} aria-label={t("deleteKey")}><Trash2 size={15} /></button>
              </div>
              {#if keyStateHint(snapshot.hasDeeplKey)}
                <small class="field-hint">{keyStateHint(snapshot.hasDeeplKey)}</small>
              {/if}
            </label>
            <label>
              <span>{t("googleKey")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "googleKey")} on:mouseenter={() => showHelp("googleKey")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "googleKey"}<span class="help-popover">{help("googleKey")}</span>{/if}</button></span>
              <div class="inline">
                <input bind:value={googleKey} type="password" placeholder={t("storedSecret")} />
                <button class="primary" on:click={() => saveKey("google", googleKey)} disabled={!googleKey.trim()} title={t("keySave")} aria-label={t("keySave")}><Save size={15} /></button>
                <button on:click={() => clearKey("google")} title={t("deleteKey")} aria-label={t("deleteKey")}><Trash2 size={15} /></button>
              </div>
              {#if keyStateHint(snapshot.hasGoogleKey)}
                <small class="field-hint">{keyStateHint(snapshot.hasGoogleKey)}</small>
              {/if}
            </label>
            <label>
              <span>{t("yandexKey")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "yandexKey")} on:mouseenter={() => showHelp("yandexKey")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "yandexKey"}<span class="help-popover">{help("yandexKey")}</span>{/if}</button></span>
              <div class="inline">
                <input bind:value={yandexKey} type="password" placeholder={t("storedSecret")} />
                <button class="primary" on:click={() => saveKey("yandex", yandexKey)} disabled={!yandexKey.trim()} title={t("keySave")} aria-label={t("keySave")}><Save size={15} /></button>
                <button on:click={() => clearKey("yandex")} title={t("deleteKey")} aria-label={t("deleteKey")}><Trash2 size={15} /></button>
              </div>
              {#if keyStateHint(snapshot.hasYandexKey)}
                <small class="field-hint">{keyStateHint(snapshot.hasYandexKey)}</small>
              {/if}
            </label>
            <label>
              <span>{t("yandexFolderId")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "yandexFolderId")} on:mouseenter={() => showHelp("yandexFolderId")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "yandexFolderId"}<span class="help-popover">{help("yandexFolderId")}</span>{/if}</button></span>
              <div class="inline">
                <input bind:value={config.yandexFolderId} placeholder={t("placeholderFolderId")} />
                <button on:click={() => config && (config.yandexFolderId = "")} title={t("clearField")} aria-label={t("clearField")}><Trash2 size={15} /></button>
              </div>
            </label>
            <label>
              <span>{t("localBearer")} <button type="button" class="help" on:click={(event) => toggleHelp(event, "localBearer")} on:mouseenter={() => showHelp("localBearer")} on:mouseleave={scheduleHelpClose}><CircleHelp size={13} />{#if activeHelp === "localBearer"}<span class="help-popover">{help("localBearer")}</span>{/if}</button></span>
              <div class="inline">
                <input bind:value={localKey} type="password" placeholder={t("optionalLocalServer")} />
                <button class="primary" on:click={() => saveKey("openai-compatible", localKey)} disabled={!localKey.trim()} title={t("keySave")} aria-label={t("keySave")}><Save size={15} /></button>
                <button on:click={() => clearKey("openai-compatible")} title={t("deleteKey")} aria-label={t("deleteKey")}><Trash2 size={15} /></button>
              </div>
              {#if keyStateHint(snapshot.hasLocalKey)}
                <small class="field-hint">{keyStateHint(snapshot.hasLocalKey)}</small>
              {/if}
            </label>
          </div>
          </div>
        </section>
      {:else if tab === "history"}
        <section class="history-list">
        <div class="history-head">
          <strong>{t("localHistory")}</strong>
          <button on:click={clearLocalHistory} disabled={!snapshot.history.length}><Trash2 size={16} /> {t("clear")}</button>
        </div>
        {#if !config.historyEnabled}
          <p>{t("historyDisabled")}</p>
        {:else if !snapshot.history.length}
          <p>{t("noHistory")}</p>
        {:else}
          {#each snapshot.history as item}
            <article>
              <div class="history-item-head">
                <small>{historyLanguageLabel(item.sourceLang)} -> {historyLanguageLabel(item.targetLang)}</small>
                <button class="icon small" title={t("deleteEntry")} aria-label={t("deleteEntry")} on:click={() => deleteHistoryEntry(item.id)}>
                  <Trash2 size={13} />
                </button>
              </div>
              <p>{item.sourceText}</p>
              <strong>{item.translatedText}</strong>
            </article>
          {/each}
        {/if}
        </section>
      {:else}
        <section class="vocabulary-list">
          <div class="vocabulary-header">
            <strong>{t("vocabulary")}</strong>
            <div class="vocabulary-export">
              <span>{t("vocabExport")}</span>
              <button on:click={() => exportSavedWords("json")} disabled={!vocabulary.length}>JSON</button>
              <button on:click={() => exportSavedWords("csv")} disabled={!vocabulary.length}>CSV</button>
              <button on:click={() => exportSavedWords("tsv")} disabled={!vocabulary.length}>TSV</button>
            </div>
          </div>
          {#if exportPath}
            <p class="inline-note" role="status">{t("vocabExported")}: {exportPath}</p>
          {/if}
          {#if vocabularyError}
            <p class="inline-note error-note" role="alert">{vocabularyError}</p>
          {:else if !vocabulary.length}
            <p class="muted">{t("vocabEmpty")}</p>
          {:else}
            {#each vocabulary as item (item.language + ":" + item.word)}
              <article class="vocabulary-word">
                <div class="history-item-head">
                  <strong>{item.word} <small>({item.language})</small></strong>
                  <button class="icon small" title={t("removeSavedWord")} aria-label={t("removeSavedWord")} on:click={() => removeVocabularyWord(item)}>
                    <Trash2 size={14} />
                  </button>
                </div>
                <p class="vocabulary-translation">{item.translation}</p>
                {#if item.definition}<p class="muted">{item.definition}</p>{/if}
                {#if item.example}<p class="word-example">{item.example}</p>{/if}
                <small class="word-counter">{t("wordSeen").replace("{count}", String(item.seenCount))}</small>
              </article>
            {/each}
          {/if}
          <p class="dictionary-license">{t("dictionaryOnlineNote")}: <a href="https://freedictionaryapi.com/" target="_blank" rel="noopener noreferrer">FreeDictionaryAPI.com</a> · Wiktionary (CC BY-SA).</p>
        </section>
      {/if}
    {:else}
      <section class="loading">{t("loading")}</section>
    {/if}
  </section>
</main>

{#if showAccelInfo}
  <div
    class="accel-modal-backdrop"
    role="presentation"
    on:click={(event) => { if (!gpuBusy && event.target === event.currentTarget) showAccelInfo = false; }}
  >
    <div class="accel-modal" role="dialog" tabindex="-1" aria-modal="true" aria-label={t("accelInfoTitle")}>
      <div class="accel-modal-head">
        <Zap size={18} />
        <h2>{t("accelInfoTitle")}</h2>
      </div>
      {#if gpuBusy}
        <p>{gpuMessage || (snapshot?.runtime.gpuVendor === "amd" || snapshot?.runtime.gpuVendor === "intel" ? t("accelVulkanWorking") : t("accelWorking"))}</p>
        <div class="accel-progress"><div class="accel-progress-fill" style={`width: ${Math.round(gpuProgress * 100)}%`}></div></div>
        {#if snapshot?.runtime.gpuVendor !== "amd" && snapshot?.runtime.gpuVendor !== "intel"}<p class="accel-soon">{t("accelNoCancel")}</p>{/if}
      {:else if snapshot?.runtime.gpuVendor === "nvidia"}
        <p>{t("accelInfoBody")}</p>
        <p>{accelText("accelInfoBodyGpu", uiLang)}</p>
        <p class="accel-soon">{t("accelInfoSize")}</p>
        {#if gpuError}
          <p class="error-note"><strong>{t("accelErrorTitle")}</strong> — {gpuError}</p>
        {/if}
        <div class="accel-modal-actions">
          <button type="button" class="ghost" on:click={() => (showAccelInfo = false)}>{t("accelCancel")}</button>
          <button type="button" class="primary" on:click={enableGpu}>{gpuError ? t("accelRetry") : t("accelInfoAction")}</button>
        </div>
      {:else if snapshot?.runtime.gpuVendor === "amd" || snapshot?.runtime.gpuVendor === "intel"}
        <p>{t("accelInfoBody")}</p>
        <p>{accelText("accelInfoBodyGpu", uiLang)}</p>
        <p class="accel-soon">{t("accelVulkanInfoSize")}</p>
        {#if gpuError}
          <p class="error-note"><strong>{t("accelErrorTitle")}</strong> — {gpuError}</p>
        {/if}
        <div class="accel-modal-actions">
          <button type="button" class="ghost" on:click={() => (showAccelInfo = false)}>{t("accelCancel")}</button>
          <button type="button" class="primary" on:click={enableVulkan}>{gpuError ? t("accelRetry") : t("accelInfoAction")}</button>
        </div>
      {:else}
        <p>{t("accelInfoBody")}</p>
        <p class="accel-soon">{t("accelInfoSoon")}</p>
        <button type="button" class="primary" on:click={() => (showAccelInfo = false)}>{t("accelClose")}</button>
      {/if}
    </div>
  </div>
{/if}

<style>
  :global(*) {
    box-sizing: border-box;
  }

  :global(:root) {
    --ui-scale: 1;
    --bg: #f4f6fb;
    --surface: #ffffff;
    --surface-soft: #eef1f8;
    --text: #141824;
    --muted-text: #5b647a;
    --border: #dfe4f0;
    --control-border: #c9d1e4;
    --button-bg: #ffffff;
    --button-hover: #f0f3fa;
    --primary: #4663eb;
    --primary-hover: #3551d8;
    --primary-soft: rgba(70, 99, 235, 0.14);
    --rail-active: #4663eb;
    --shadow: rgba(15, 23, 42, 0.12);
    --warn-bg: #fffbeb;
    --warn-text: #b45309;
    --warn-border: #fde68a;
    --ok-bg: #ecfdf3;
    --ok-text: #15803d;
    --ok-border: #bbf7d0;
    --err-bg: #fef2f2;
    --err-text: #b91c1c;
    --err-border: #fecaca;
  }

  :global(:root[data-theme="dark"]) {
    --bg: #0f1117;
    --surface: #161922;
    --surface-soft: #1e2330;
    --text: #f0f2f8;
    --muted-text: #949db5;
    --border: #272d3f;
    --control-border: #384057;
    --button-bg: #1e2330;
    --button-hover: #262c3d;
    --primary: #6382ff;
    --primary-hover: #7a95ff;
    --primary-soft: rgba(99, 130, 255, 0.18);
    --rail-active: #6382ff;
    --shadow: rgba(0, 0, 0, 0.45);
    --warn-bg: rgba(245, 158, 11, 0.14);
    --warn-text: #fbbf24;
    --warn-border: rgba(251, 191, 36, 0.32);
    --ok-bg: rgba(34, 197, 94, 0.14);
    --ok-text: #4ade80;
    --ok-border: rgba(74, 222, 128, 0.32);
    --err-bg: rgba(239, 68, 68, 0.14);
    --err-text: #f87171;
    --err-border: rgba(248, 113, 113, 0.34);
    color-scheme: dark;
  }

  :global(html),
  :global(body) {
    height: 100%;
    overflow: hidden;
  }

  :global(body) {
    margin: 0;
    min-width: 0;
    color: var(--text);
    background: var(--bg);
    font-family:
      Inter, ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
  }

  button,
  input,
  select,
  textarea {
    font: inherit;
  }

  button {
    min-height: 30px;
    border: 1px solid var(--control-border);
    border-radius: 7px;
    color: var(--text);
    background: var(--button-bg);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 0 10px;
    cursor: pointer;
    transition: background-color 0.12s ease, border-color 0.12s ease;
  }

  button:hover {
    border-color: var(--primary);
    background: var(--button-hover);
  }

  button:disabled {
    cursor: default;
    opacity: 0.55;
  }

  button:focus-visible,
  input:focus-visible,
  select:focus-visible,
  textarea:focus-visible,
  a:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 2px;
  }

  .primary {
    color: #ffffff;
    border-color: var(--primary);
    background: var(--primary);
  }

  .primary:hover {
    border-color: var(--primary-hover);
    background: var(--primary-hover);
  }

  pre.runtime-log {
    margin: 8px 0 0;
    max-height: 240px;
    overflow: auto;
    padding: 10px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface-soft);
    white-space: pre-wrap;
    word-break: break-word;
    font-size: 12px;
    line-height: 1.35;
  }

  .shell {
    width: calc(100vw / var(--ui-scale));
    height: calc(100vh / var(--ui-scale));
    padding: 8px;
    display: grid;
    grid-template-columns: 44px minmax(0, 1fr);
    gap: 8px;
    overflow: hidden;
    transform: scale(var(--ui-scale));
    transform-origin: 0 0;
  }

  .rail {
    width: 44px;
    margin: 0;
    padding: 8px 6px;
    display: grid;
    grid-template-rows: 32px 1fr;
    gap: 10px;
    align-content: start;
    align-self: start;
    justify-items: center;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
  }

  option {
    color: var(--text);
    background: var(--surface);
  }

  .mark {
    width: 30px;
    height: 30px;
    padding: 0;
    border: 1px solid var(--primary);
    border-radius: 8px;
    color: #ffffff;
    background: var(--primary);
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 13px;
    font-weight: 800;
  }

  .mark:hover,
  .mark:focus-visible {
    color: #ffffff;
    border-color: var(--primary-hover);
    background: var(--primary-hover);
    box-shadow: 0 0 0 2px var(--primary-soft);
  }

  nav {
    display: grid;
    align-content: start;
    gap: 7px;
    justify-items: center;
    width: 100%;
  }

  nav button {
    width: 30px;
    height: 30px;
    min-height: 30px;
    padding: 0;
  }

  nav button.active {
    color: #ffffff;
    border-color: var(--rail-active);
    background: var(--rail-active);
  }

  .workspace {
    min-width: 0;
    min-height: 0;
    display: grid;
    grid-template-rows: minmax(0, 1fr);
    overflow: hidden;
    padding: 0;
  }

  .translate-view {
    min-height: 0;
    display: grid;
    grid-template-rows: auto minmax(180px, 1fr) auto auto auto;
    gap: 8px;
    overflow-x: hidden;
    overflow-y: auto;
    scrollbar-width: thin;
    overscroll-behavior: contain;
  }

  .toolbar {
    min-height: 40px;
    padding: 6px 8px;
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
  }

  .toolbar > label {
    flex: 1 1 115px;
    min-width: 105px;
  }

  .toolbar > label.combo-label {
    flex: 1.4 1 130px;
    min-width: 120px;
  }

  .toolbar > label select,
  .toolbar > label .combo,
  .toolbar > label .combo-button {
    min-width: 0;
  }

  .run-label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .toolbar > button,
  .toolbar > .zoom-controls {
    flex: 0 0 auto;
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }

  label {
    display: grid;
    gap: 5px;
    min-width: 0;
    color: var(--muted-text);
    font-size: 12px;
    font-weight: 600;
  }

  input,
  select,
  textarea {
    width: 100%;
    max-width: 100%;
    min-width: 0;
    border: 1px solid var(--control-border);
    border-radius: 7px;
    color: var(--text);
    background: var(--surface);
  }

  label > span,
  .group-head {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    flex-wrap: wrap;
  }

  .group-head {
    justify-content: space-between;
  }

  .help {
    position: relative;
    width: 18px;
    height: 18px;
    min-height: 18px;
    padding: 0;
    display: inline-grid;
    place-items: center;
    flex: 0 0 18px;
    gap: 0;
    color: var(--muted-text);
    border-color: transparent;
    border-radius: 999px;
    background: transparent;
    line-height: 1;
    vertical-align: middle;
  }

  .help :global(svg) {
    display: block;
    width: 13px;
    height: 13px;
  }

  .help:hover,
  .help:focus-visible {
    color: var(--text);
    border-color: transparent;
    background: var(--surface-soft);
  }

  .help-popover {
    position: absolute;
    z-index: 40;
    left: 0;
    top: calc(100% + 6px);
    width: min(250px, 55vw);
    padding: 8px 10px;
    color: var(--text);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 10px 28px var(--shadow);
    font-size: 12px;
    font-weight: 500;
    line-height: 1.4;
    text-align: left;
    pointer-events: none;
  }

  .settings-side .help-popover {
    left: auto;
    right: 0;
  }

  .combo {
    position: relative;
  }

  .combo-button {
    width: 100%;
    justify-content: space-between;
    background: var(--surface);
  }

  .combo-button span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .combo-menu {
    position: absolute;
    z-index: 30;
    top: calc(100% + 4px);
    left: 0;
    width: min(260px, 70vw);
    padding: 6px;
    display: grid;
    gap: 6px;
    border: 1px solid var(--control-border);
    border-radius: 9px;
    background: var(--surface);
    box-shadow: 0 12px 30px var(--shadow);
  }

  .combo-target .combo-menu {
    left: auto;
    right: 0;
  }

  .combo-options {
    max-height: 220px;
    display: grid;
    gap: 3px;
    overflow: auto;
  }

  .combo-options button {
    width: 100%;
    min-height: 30px;
    justify-content: flex-start;
    border-color: transparent;
    background: transparent;
  }

  .combo-options button:hover,
  .combo-options button.active {
    border-color: var(--border);
    background: var(--surface-soft);
  }

  .combo-group {
    font-size: 10px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--muted-text);
    padding: 2px 6px 0;
  }

  .combo-hint {
    font-size: 11px;
    color: var(--muted-text);
    padding: 4px 6px 2px;
  }

  .combo-divider {
    height: 1px;
    background: var(--border);
    margin: 4px 0;
  }

  input,
  select {
    height: 32px;
    padding: 0 9px;
  }

  textarea {
    min-height: 0;
    height: 100%;
    resize: none;
    padding: 8px 10px;
    line-height: 1.5;
  }

  .prompt-template {
    min-height: 92px;
    height: auto;
  }

  .icon {
    width: 30px;
    padding: 0;
  }

  .small {
    width: 26px;
    height: 26px;
    min-height: 26px;
  }

  .run {
    min-width: 96px;
  }

  .zoom-controls {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-left: auto;
  }

  .zoom-value {
    min-width: 44px;
    padding: 0 6px;
    font-size: 12px;
  }

  .translate-grid {
    min-height: 0;
    padding: 0;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    overflow: hidden;
  }

  .pane {
    min-width: 0;
    min-height: 0;
    display: grid;
    grid-template-rows: minmax(0, 1fr) 28px;
    gap: 6px;
    padding: 6px 8px 8px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
    transition: border-color 0.12s ease, box-shadow 0.12s ease;
  }

  .pane:focus-within {
    border-color: var(--primary);
    box-shadow: 0 0 0 2px var(--primary-soft);
  }

  .pane textarea {
    border: 0;
    border-radius: 6px;
    padding: 6px;
    background: transparent;
  }

  .pane textarea:focus-visible {
    outline: none;
  }

  .pane-actions,
  .inline {
    display: flex;
    gap: 6px;
    align-items: center;
    min-width: 0;
  }

  .inline input {
    flex: 1 1 0;
    min-width: 0;
  }

  .inline button {
    flex: 0 0 auto;
  }

  .dictionary-panel {
    min-height: 0;
    max-height: min(32vh, 250px);
    margin-top: 0;
    padding: 10px 12px;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    gap: 6px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
  }

  .dictionary-head,
  .dictionary-title,
  .dictionary-attribution,
  .vocabulary-header,
  .vocabulary-export {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .dictionary-head,
  .vocabulary-header {
    justify-content: space-between;
  }

  .dictionary-title strong {
    font-size: 14px;
  }

  .word-status,
  .dictionary-pronunciation,
  .dictionary-attribution,
  .dictionary-license,
  .word-counter {
    color: var(--muted-text);
    font-size: 12px;
  }

  .word-save {
    min-height: 28px;
    font-size: 12px;
  }

  .dictionary-meanings {
    min-height: 0;
    overflow: auto;
    padding-right: 5px;
  }

  .dictionary-meaning {
    padding: 7px 0;
    border-bottom: 1px solid var(--border);
  }

  .dictionary-meaning:last-child {
    border-bottom: 0;
  }

  .dictionary-meaning p {
    margin: 3px 0;
    font-size: 12px;
    line-height: 1.45;
  }

  .dictionary-meaning em,
  .meaning-extras {
    color: var(--muted-text);
  }

  .dictionary-meaning .meaning-example {
    padding-left: 10px;
    border-left: 2px solid var(--primary);
  }

  .dictionary-pronunciation,
  .dictionary-message {
    margin: 2px 0 4px;
  }

  .dictionary-attribution {
    padding-top: 4px;
    border-top: 1px solid var(--border);
  }

  .dictionary-attribution a,
  .dictionary-license a {
    color: var(--text);
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .vocabulary-list {
    min-height: 0;
    overflow: auto;
    padding: 4px;
    display: grid;
    gap: 10px;
    align-content: start;
  }

  .vocabulary-export {
    font-size: 12px;
  }

  .vocabulary-export button {
    min-height: 28px;
  }

  .vocabulary-word {
    gap: 5px;
  }

  .vocabulary-word small {
    font-weight: 400;
  }

  .vocabulary-word .vocabulary-translation {
    font-weight: 600;
  }

  .vocabulary-word .word-example {
    color: var(--muted-text);
    font-style: italic;
  }

  .translate-footer {
    padding: 0;
    display: grid;
    gap: 6px;
  }

  .toolbar-error {
    flex: 1 1 100%;
    margin: 0;
    padding: 6px 10px;
    border-radius: 7px;
    font-size: 12px;
    line-height: 1.4;
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .error-note {
    border: 1px solid var(--err-border);
    background: var(--err-bg);
    color: var(--err-text);
  }

  .footer-bar {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    min-height: 18px;
  }

  .footer-bar.minimal {
    min-height: 12px;
    opacity: 0.55;
  }

  .footer-toggle :global(svg) {
    transition: transform 0.15s ease;
  }

  .footer-toggle.open :global(svg) {
    transform: rotate(180deg);
  }

  .accel-banner {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 12px;
    border-radius: 10px;
    font-size: 12px;
    border: 1px solid var(--warn-border);
    background: var(--warn-bg);
    color: var(--warn-text);
  }

  .accel-banner.fast {
    border-color: var(--ok-border);
    background: var(--ok-bg);
    color: var(--ok-text);
  }

  .accel-banner :global(svg) {
    flex-shrink: 0;
  }

  .accel-message {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .accel-message strong {
    font-weight: 600;
  }

  .accel-cta {
    margin-left: auto;
    flex-shrink: 0;
    padding: 5px 12px;
    font-size: 12px;
    border-radius: 7px;
    border: 1px solid var(--warn-border);
    background: var(--surface);
    color: var(--warn-text);
    cursor: pointer;
  }

  .accel-banner.fast .accel-cta {
    border-color: var(--ok-border);
    color: var(--ok-text);
  }

  .accel-cta:hover {
    background: var(--button-hover);
  }

  .accel-modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
    background: rgba(0, 0, 0, 0.5);
  }

  .accel-modal {
    width: min(440px, 100%);
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 20px;
    border-radius: 12px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    box-shadow: 0 18px 48px var(--shadow);
  }

  .accel-modal-head {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--primary);
  }

  .accel-modal-head h2 {
    margin: 0;
    font-size: 16px;
    color: var(--text);
  }

  .accel-modal p {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
    color: var(--muted-text);
  }

  .accel-modal .accel-soon {
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--surface-soft);
    color: var(--text);
  }

  .accel-modal .primary {
    align-self: flex-end;
    margin-top: 4px;
  }

  .accel-modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 4px;
  }

  .accel-modal-actions .ghost {
    border: 1px solid var(--border);
    background: transparent;
    color: var(--text);
    border-radius: 8px;
    padding: 8px 14px;
    cursor: pointer;
  }

  .accel-modal-actions .ghost:hover {
    background: var(--surface-soft);
  }

  .accel-progress {
    height: 8px;
    border-radius: 999px;
    background: var(--surface-soft);
    overflow: hidden;
  }

  .accel-progress-fill {
    height: 100%;
    border-radius: 999px;
    background: var(--primary);
    transition: width 0.2s ease;
  }

  .range-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 8px;
    align-items: center;
  }

  .range-value {
    min-width: 52px;
    color: var(--text);
    font-size: 12px;
    text-align: right;
  }

  .pane-actions {
    justify-content: flex-start;
  }

  .pane-actions.end {
    justify-content: flex-end;
  }

  .settings-side {
    min-width: 0;
    display: grid;
    align-content: start;
    gap: 12px;
  }

  .settings-grid {
    min-height: 0;
    padding: 0 2px 4px 0;
    display: grid;
    grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
    align-items: start;
    align-content: start;
    gap: 12px;
    overflow: auto;
    scrollbar-width: thin;
  }

  .group {
    min-width: 0;
    padding: 14px;
    display: grid;
    gap: 12px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
  }

  .muted {
    margin: 0;
    color: var(--muted-text);
    font-size: 13px;
    line-height: 1.45;
    overflow-wrap: anywhere;
  }

  .running-on-line {
    margin: 2px 0 0;
    font-size: 12px;
    color: var(--muted-text);
  }

  .pill {
    min-height: 22px;
    padding: 2px 8px;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    border: 1px solid var(--border);
    border-radius: 999px;
    color: var(--muted-text);
    background: var(--surface-soft);
    font-size: 11px;
    font-weight: 700;
  }

  .pill.ok {
    color: var(--ok-text);
    border-color: var(--ok-border);
    background: var(--ok-bg);
  }

  h3 {
    margin: 0;
    color: var(--text);
    font-size: 13px;
  }

  .model-manager {
    display: grid;
    gap: 8px;
  }

  .model-card {
    min-width: 0;
    margin: 0;
    padding: 10px;
    display: grid;
    gap: 7px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
  }

  .model-card.active {
    border-color: var(--primary);
    box-shadow: 0 0 0 1px var(--primary-soft);
  }

  .model-card-head,
  .progress-meta {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .model-card-head strong {
    min-width: 0;
    color: var(--text);
    font-size: 13px;
  }

  .model-card-head span {
    color: var(--muted-text);
    font-size: 11px;
    flex-shrink: 0;
  }

  .model-card p {
    margin: 0;
    color: var(--muted-text);
    font-size: 12px;
    line-height: 1.4;
  }

  .model-card .detail {
    color: var(--text);
    opacity: 0.88;
  }

  .model-card dl {
    margin: 0;
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
  }

  .model-card dl div {
    min-width: 0;
    padding: 5px 6px;
    border: 1px solid var(--border);
    border-radius: 6px;
  }

  .model-card dt {
    color: var(--muted-text);
    font-size: 10px;
    font-weight: 700;
  }

  .model-card dd {
    margin: 1px 0 0;
    color: var(--text);
    font-size: 11px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .download-progress {
    display: grid;
    gap: 6px;
  }

  .model-card-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .model-card-actions button {
    flex: 1 1 110px;
  }

  .progress-meta {
    color: var(--muted-text);
    font-size: 11px;
  }

  progress {
    width: 100%;
    height: 8px;
    accent-color: var(--primary);
  }

  .custom-local-hint {
    padding: 8px 10px;
    border-left: 3px solid var(--primary);
    border-radius: 0 6px 6px 0;
    background: var(--surface-soft);
    font-size: 12px;
  }

  details {
    display: grid;
    gap: 10px;
  }

  summary {
    list-style: none;
    cursor: pointer;
    color: var(--text);
    font-size: 13px;
    font-weight: 800;
  }

  summary::-webkit-details-marker {
    display: none;
  }

  details[open] {
    gap: 12px;
  }

  details[open] label {
    margin-top: 8px;
  }

  h2 {
    margin: 0 0 2px;
    color: var(--text);
    font-size: 15px;
  }

  .check {
    grid-template-columns: 18px minmax(0, 1fr);
    align-items: center;
    color: var(--text);
    font-size: 13px;
    font-weight: 500;
  }

  .check input {
    width: 16px;
    height: 16px;
  }

  .field-hint {
    color: var(--muted-text);
    font-size: 11px;
    font-weight: 500;
  }

  .settings-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }

  .probe-result {
    padding: 10px 12px;
    display: grid;
    gap: 6px;
    border: 1px solid var(--ok-border);
    border-radius: 8px;
    background: var(--ok-bg);
    color: var(--ok-text);
  }

  .probe-result strong,
  .probe-result p {
    margin: 0;
  }

  .inline-note {
    margin: 0;
    padding: 8px 10px;
    border: 1px solid var(--border);
    border-radius: 8px;
    color: var(--text);
    background: var(--surface-soft);
    font-size: 12px;
    overflow-wrap: anywhere;
  }

  .inline-note.error-note {
    border-color: var(--err-border);
    color: var(--err-text);
    background: var(--err-bg);
  }

  .history-list {
    min-height: 0;
    padding: 4px;
    display: grid;
    gap: 10px;
    align-content: start;
    overflow: auto;
    scrollbar-width: thin;
  }

  .history-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .history-item-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  article {
    padding: 12px;
    display: grid;
    gap: 6px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
  }

  article p,
  article strong {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  article small {
    color: var(--muted-text);
  }

  .loading {
    padding: 22px;
  }

  .spin {
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .device-info {
    margin: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .device-info div {
    padding: 6px 8px;
    border: 1px solid var(--border);
    border-radius: 7px;
    min-width: 120px;
  }

  .device-info dt {
    color: var(--muted-text);
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
  }

  .device-info dd {
    margin: 2px 0 0;
    color: var(--text);
    font-size: 13px;
    font-weight: 700;
  }

  .device-gpu {
    color: var(--primary) !important;
  }

  @media (max-width: 760px) {
    :global(body) {
      min-width: 0;
    }

    .shell,
    .translate-grid,
    .settings-grid {
      grid-template-columns: 1fr;
    }

    .shell {
      grid-template-rows: auto minmax(0, 1fr);
    }

    .rail {
      width: 100%;
      height: auto;
      grid-template-columns: 32px 1fr;
      grid-template-rows: 1fr;
      padding: 6px 8px;
    }

    nav {
      display: flex;
      justify-content: flex-start;
    }

    textarea {
      min-height: 140px;
    }
  }

  .ai-panel {
    display: block;
    max-height: min(38vh, 320px);
    overflow: auto;
  }

  .ai-panel > summary {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    cursor: pointer;
    align-items: center;
  }

  .ai-panel > summary .muted {
    min-width: 0;
    max-width: 72%;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .ai-panel .ai-model-row {
    display: flex;
    align-items: end;
    gap: 8px;
    margin-top: 8px;
  }

  .ai-panel .ai-model-row label {
    display: grid;
    flex: 1;
    min-width: 0;
    gap: 3px;
    font-size: 11px;
  }

  .ai-panel .ai-model-row select {
    width: 100%;
    min-width: 0;
    text-overflow: ellipsis;
  }

  .ai-panel .ai-model-row button {
    flex-shrink: 0;
    max-width: 42%;
  }

  .ai-panel .ai-selected-model {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ai-panel .ai-composer {
    margin-top: 12px;
    padding-top: 10px;
    border-top: 1px solid var(--border);
  }

  .ai-panel .ai-question-label {
    display: block;
    margin: 0;
  }

  .ai-panel .ai-composer-bottom {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-top: 7px;
  }

  .ai-panel .ai-composer-bottom .muted {
    flex: 1 1 180px;
    min-width: 0;
    margin: 0;
  }

  .ai-panel .ai-composer-bottom button {
    flex: 0 0 auto;
  }

  .ai-panel textarea {
    box-sizing: border-box;
    width: 100%;
    min-height: 56px;
    height: auto;
    resize: vertical;
  }

  .ai-panel .muted {
    font-size: 11px;
    margin: 7px 0;
  }

  .ai-panel .ai-answer {
    margin-top: 12px;
    border-top: 1px solid var(--border);
    padding-top: 10px;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
    font-size: 13px;
  }

  .ai-panel .ai-answer p {
    margin: 6px 0 0;
  }

  .ai-panel .ai-user-question {
    font-weight: 600;
    font-size: 12px;
    padding: 6px 8px;
    border-left: 2px solid var(--primary);
    white-space: pre-wrap;
  }

  .ai-panel .ai-question-label > span {
    display: block;
    font-size: 11px;
    margin-bottom: 5px;
  }

  .ai-settings {
    min-width: 0;
  }

  .ai-settings input,
  .ai-settings textarea {
    min-width: 0;
    max-width: 100%;
    box-sizing: border-box;
  }

  .ai-settings .toggle-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .ai-settings .toggle-row input {
    width: auto;
  }

  .ai-settings .ai-model-picker {
    width: 100%;
    max-width: 100%;
    text-overflow: ellipsis;
  }

  .ai-panel .ai-reasoning {
    margin-top: 9px;
    font-size: 12px;
  }

  .ai-panel .ai-reasoning summary {
    cursor: pointer;
  }

  .ai-panel .ai-reasoning p {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
