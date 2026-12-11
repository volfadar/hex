//! Labs › OpenRouter cloud transcription's strings, and the speech-model picker's
//! words for a model that runs in the cloud. Kept beside the main table so
//! it stays under the source cap, like `middle_mouse`.
//!
//! Not yet reviewed by native speakers, like their neighbouring tables.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("OpenRouter cloud transcription", ["Transkrypcja w chmurze OpenRouter", "OpenRouter 云端转写", "OpenRouter クラウド文字起こし", "OpenRouter-Transkription in der Cloud", "Transcripción en la nube de OpenRouter", "Хмарне розпізнавання OpenRouter"]),
    ("Send dictation audio to OpenRouter's hosted Qwen3-ASR model instead of running speech recognition on this computer", ["Wysyła dźwięk dyktowania do modelu Qwen3-ASR hostowanego przez OpenRouter, zamiast rozpoznawać mowę na tym komputerze", "将听写音频发送到 OpenRouter 托管的 Qwen3-ASR 模型，而不是在这台电脑上运行语音识别", "音声入力の音声をこのコンピューターではなく、OpenRouter がホストする Qwen3-ASR モデルに送ります", "Sendet Diktier-Audio an OpenRouters gehostetes Qwen3-ASR-Modell, statt die Spracherkennung auf diesem Computer auszuführen", "Envía el audio del dictado al modelo Qwen3-ASR alojado por OpenRouter en lugar de ejecutar el reconocimiento de voz en este ordenador", "Надсилає аудіо диктування на модель Qwen3-ASR, розміщену в OpenRouter, замість розпізнавання мовлення на цьому комп'ютері"]),
    ("Cloud", ["Chmura", "云端", "クラウド", "Cloud", "Nube", "Хмара"]),
    ("OpenRouter's hosted Qwen3-ASR. Your audio leaves this computer", ["Qwen3-ASR w chmurze OpenRouter. Twój dźwięk opuszcza ten komputer", "OpenRouter 托管的 Qwen3-ASR。你的音频会离开这台电脑", "OpenRouter がホストする Qwen3-ASR。音声はこのコンピューターから送られます", "OpenRouters gehostetes Qwen3-ASR. Dein Audio verlässt diesen Computer", "El Qwen3-ASR alojado por OpenRouter. Tu audio sale de este ordenador", "Qwen3-ASR, розміщений у OpenRouter. Ваше аудіо залишає цей комп'ютер"]),
];

pub(super) const FRENCH: &[(&str, &str)] = &[
    (
        "OpenRouter cloud transcription",
        "Transcription dans le cloud OpenRouter",
    ),
    (
        "Send dictation audio to OpenRouter's hosted Qwen3-ASR model instead of running speech recognition on this computer",
        "Envoie l'audio du dictage vers le modèle Qwen3-ASR hébergé par OpenRouter au lieu d'effectuer la reconnaissance vocale sur cet ordinateur",
    ),
    ("Cloud", "Cloud"),
    (
        "OpenRouter's hosted Qwen3-ASR. Your audio leaves this computer",
        "Le Qwen3-ASR hébergé par OpenRouter. Votre audio quitte cet ordinateur",
    ),
];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    (
        "OpenRouter cloud transcription",
        "Transcrição na nuvem da OpenRouter",
    ),
    (
        "Send dictation audio to OpenRouter's hosted Qwen3-ASR model instead of running speech recognition on this computer",
        "Envia o áudio da ditação para o modelo Qwen3-ASR hospedado pela OpenRouter em vez de fazer o reconhecimento de fala neste computador",
    ),
    ("Cloud", "Nuvem"),
    (
        "OpenRouter's hosted Qwen3-ASR. Your audio leaves this computer",
        "O Qwen3-ASR hospedado pela OpenRouter. O seu áudio sai deste computador",
    ),
];

pub(super) const RUSSIAN: &[(&str, &str)] = &[
    (
        "OpenRouter cloud transcription",
        "Облачная транскрипция OpenRouter",
    ),
    (
        "Send dictation audio to OpenRouter's hosted Qwen3-ASR model instead of running speech recognition on this computer",
        "Отправляет аудио диктовки в размещённую OpenRouter модель Qwen3-ASR вместо распознавания речи на этом компьютере",
    ),
    ("Cloud", "Облако"),
    (
        "OpenRouter's hosted Qwen3-ASR. Your audio leaves this computer",
        "Qwen3-ASR, размещённый в OpenRouter. Ваше аудио покидает этот компьютер",
    ),
];

pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    (
        "OpenRouter cloud transcription",
        "OpenRouter felhőalapú átírás",
    ),
    (
        "Send dictation audio to OpenRouter's hosted Qwen3-ASR model instead of running speech recognition on this computer",
        "A diktálás hangját a OpenRouter által hosztolt Qwen3-ASR modellhez küldi, ahelyett hogy ezen a számítógépen futtatná a beszédfelismerést",
    ),
    ("Cloud", "Felhő"),
    (
        "OpenRouter's hosted Qwen3-ASR. Your audio leaves this computer",
        "A OpenRouter által hosztolt Qwen3-ASR. A hangod elhagyja ezt a számítógépet",
    ),
];

pub(super) const TURKISH: &[(&str, &str)] = &[
    (
        "OpenRouter cloud transcription",
        "OpenRouter bulut transkripsiyonu",
    ),
    (
        "Send dictation audio to OpenRouter's hosted Qwen3-ASR model instead of running speech recognition on this computer",
        "Konuşma tanımayı bu bilgisayarda çalıştırmak yerine dikte sesini OpenRouter'un barındırdığı Qwen3-ASR modeline gönderir",
    ),
    ("Cloud", "Bulut"),
    (
        "OpenRouter's hosted Qwen3-ASR. Your audio leaves this computer",
        "OpenRouter'un barındırdığı Qwen3-ASR. Sesiniz bu bilgisayardan ayrılır",
    ),
];
