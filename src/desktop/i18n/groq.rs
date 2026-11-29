//! Labs › Groq cloud transcription's strings, and the speech-model picker's
//! words for a model that runs in the cloud. Kept beside the main table so
//! it stays under the source cap, like `middle_mouse`.
//!
//! Not yet reviewed by native speakers, like their neighbouring tables.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Groq cloud transcription", ["Transkrypcja w chmurze Groq", "Groq 云端转写", "Groq クラウド文字起こし", "Groq-Transkription in der Cloud", "Transcripción en la nube de Groq", "Хмарне розпізнавання Groq"]),
    ("Send dictation audio to Groq's hosted Whisper model instead of running speech recognition on this computer", ["Wysyła dźwięk dyktowania do modelu Whisper hostowanego przez Groq, zamiast rozpoznawać mowę na tym komputerze", "将听写音频发送到 Groq 托管的 Whisper 模型，而不是在这台电脑上运行语音识别", "音声入力の音声をこのコンピューターではなく、Groq がホストする Whisper モデルに送ります", "Sendet Diktier-Audio an Groqs gehostetes Whisper-Modell, statt die Spracherkennung auf diesem Computer auszuführen", "Envía el audio del dictado al modelo Whisper alojado por Groq en lugar de ejecutar el reconocimiento de voz en este ordenador", "Надсилає аудіо диктування на модель Whisper, розміщену в Groq, замість розпізнавання мовлення на цьому комп'ютері"]),
    ("Cloud", ["Chmura", "云端", "クラウド", "Cloud", "Nube", "Хмара"]),
    ("Groq's hosted Whisper. Your audio leaves this computer", ["Whisper w chmurze Groq. Twój dźwięk opuszcza ten komputer", "Groq 托管的 Whisper。你的音频会离开这台电脑", "Groq がホストする Whisper。音声はこのコンピューターから送られます", "Groqs gehostetes Whisper. Dein Audio verlässt diesen Computer", "El Whisper alojado por Groq. Tu audio sale de este ordenador", "Whisper, розміщений у Groq. Ваше аудіо залишає цей комп'ютер"]),
];

pub(super) const FRENCH: &[(&str, &str)] = &[
    (
        "Groq cloud transcription",
        "Transcription dans le cloud Groq",
    ),
    (
        "Send dictation audio to Groq's hosted Whisper model instead of running speech recognition on this computer",
        "Envoie l'audio du dictage vers le modèle Whisper hébergé par Groq au lieu d'effectuer la reconnaissance vocale sur cet ordinateur",
    ),
    ("Cloud", "Cloud"),
    (
        "Groq's hosted Whisper. Your audio leaves this computer",
        "Le Whisper hébergé par Groq. Votre audio quitte cet ordinateur",
    ),
];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Groq cloud transcription", "Transcrição na nuvem da Groq"),
    (
        "Send dictation audio to Groq's hosted Whisper model instead of running speech recognition on this computer",
        "Envia o áudio da ditação para o modelo Whisper hospedado pela Groq em vez de fazer o reconhecimento de fala neste computador",
    ),
    ("Cloud", "Nuvem"),
    (
        "Groq's hosted Whisper. Your audio leaves this computer",
        "O Whisper hospedado pela Groq. O seu áudio sai deste computador",
    ),
];

pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Groq cloud transcription", "Облачная транскрипция Groq"),
    (
        "Send dictation audio to Groq's hosted Whisper model instead of running speech recognition on this computer",
        "Отправляет аудио диктовки в размещённую Groq модель Whisper вместо распознавания речи на этом компьютере",
    ),
    ("Cloud", "Облако"),
    (
        "Groq's hosted Whisper. Your audio leaves this computer",
        "Whisper, размещённый в Groq. Ваше аудио покидает этот компьютер",
    ),
];

pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Groq cloud transcription", "Groq felhőalapú átírás"),
    (
        "Send dictation audio to Groq's hosted Whisper model instead of running speech recognition on this computer",
        "A diktálás hangját a Groq által hosztolt Whisper modellhez küldi, ahelyett hogy ezen a számítógépen futtatná a beszédfelismerést",
    ),
    ("Cloud", "Felhő"),
    (
        "Groq's hosted Whisper. Your audio leaves this computer",
        "A Groq által hosztolt Whisper. A hangod elhagyja ezt a számítógépet",
    ),
];

pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Groq cloud transcription", "Groq bulut transkripsiyonu"),
    (
        "Send dictation audio to Groq's hosted Whisper model instead of running speech recognition on this computer",
        "Konuşma tanımayı bu bilgisayarda çalıştırmak yerine dikte sesini Groq'un barındırdığı Whisper modeline gönderir",
    ),
    ("Cloud", "Bulut"),
    (
        "Groq's hosted Whisper. Your audio leaves this computer",
        "Groq'un barındırdığı Whisper. Sesiniz bu bilgisayardan ayrılır",
    ),
];
