//! OpenRouter's hosted speech models: one whole-clip request to OpenRouter's
//! OpenAI-compatible transcription endpoint (`/api/v1/audio/transcriptions`).
//!
//! Ported from goldnessliang/hex's Groq client (feature/groq-whisper-stt),
//! with OpenRouter's endpoint, Qwen3-ASR 1.7B as the model, and word times.
//!
//! The clip is streamed as a 16 kHz mono WAV file, so the audio is never
//! copied into a second buffer and never touches this computer's disk. The
//! request carries the vocabulary as the model's context prompt and the
//! language the model was picked for. Leave the language on Auto for mixed
//! speech: Qwen3-ASR given a language hint translates into it.
//!
//! The API key comes from `$OPENROUTER_API_KEY`, or from an owner-only
//! credential file in Hex's support folder. It is never written to
//! `settings.json`, never logged, and never leaves the machine except in the
//! request's `Authorization` header.

use std::io::{self, Read};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use color_eyre::eyre::{Result, WrapErr, bail, eyre};
use serde::Deserialize;

use crate::transcription::models::{AUTO_LANGUAGE, TranscriptionSelection};
use crate::transcription::transcript::{TimestampLevel, Transcript, TranscriptSegment};

/// The OpenRouter model every request names.
pub(crate) const MODEL: &str = "qwen/qwen3-asr-1.7b";

/// OpenRouter's OpenAI-compatible transcription endpoint.
const ENDPOINT: &str = "https://openrouter.ai/api/v1/audio/transcriptions";

/// How OpenRouter's dashboard names the app sending the requests.
const APP_TITLE: &str = "Hex (OpenRouter fork)";

/// The environment variable holding the API key.
const KEY_ENV: &str = "OPENROUTER_API_KEY";

/// How many characters of vocabulary the context prompt carries, the same
/// budget a local Whisper's prompt slot holds.
const PROMPT_CHARS: usize = 500;

/// How long one request may take: the upload, OpenRouter's transcription, and the
/// answer.
const TIMEOUT: Duration = Duration::from_secs(120);

/// The largest answer Hex reads, so a broken server cannot exhaust memory.
const MAX_ANSWER_BYTES: u64 = 4 * 1024 * 1024;

/// The bytes one read of the WAV stream carries.
const CHUNK: usize = 8 * 1024;

/// Where Hex reads an OpenRouter API key from when the environment has none: an
/// owner-only file in its support folder.
pub(crate) fn credential_path() -> Result<PathBuf> {
    Ok(crate::app_paths::support_dir()?.join("openrouter.key"))
}

/// The API key, from `$OPENROUTER_API_KEY` or the owner-only credential file.
/// `None` when neither holds one.
pub(crate) fn api_key() -> Option<String> {
    if let Some(key) = std::env::var(KEY_ENV)
        .ok()
        .map(|key| key.trim().to_owned())
        .filter(|key| !key.is_empty())
    {
        return Some(key);
    }
    read_credential_file()
}

/// The key in the credential file, trimmed; `None` when the file is missing
/// or holds nothing.
fn read_credential_file() -> Option<String> {
    let path = credential_path().ok()?;
    let text = std::fs::read_to_string(path).ok()?;
    let key = text.trim();
    (!key.is_empty()).then(|| key.to_owned())
}

/// Whether an OpenRouter API key is available now, so the cloud model can run.
pub(crate) fn has_api_key() -> bool {
    api_key().is_some()
}

/// Why no key was found, in a person's words: where to put one.
pub(crate) fn missing_key() -> String {
    let path = credential_path()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "Hex's support folder".to_owned());
    format!("OpenRouter needs an API key: set {KEY_ENV}, or save the key in {path}")
}

/// The API key, or why there is none: a cloud model's whole install.
pub(crate) fn require_api_key() -> Result<()> {
    api_key().map(|_| ()).ok_or_else(|| eyre!(missing_key()))
}

/// OpenRouter's hosted Qwen3-ASR, loaded for one selection.
pub(crate) struct OpenRouterTranscriber {
    selection: TranscriptionSelection,
    key: String,
}

impl OpenRouterTranscriber {
    /// Loads the model for `selection`: it has no weights, so this only
    /// reads the API key.
    pub(crate) fn load(selection: &TranscriptionSelection) -> Result<Self> {
        let key = api_key().ok_or_else(|| eyre!(missing_key()))?;
        Ok(Self {
            selection: selection.clone(),
            key,
        })
    }

    /// Whether this model is the one `selection` names.
    pub(crate) fn matches_selection(&self, selection: &TranscriptionSelection) -> bool {
        &self.selection == selection
    }

    /// The selection this model was loaded for.
    pub(crate) fn selection(&self) -> &TranscriptionSelection {
        &self.selection
    }

    /// The finest timings this model gives: Qwen3-ASR on OpenRouter answers
    /// with each word's own start and end.
    pub(crate) fn timestamps(&self) -> TimestampLevel {
        TimestampLevel::Word
    }

    /// The clip's text, as OpenRouter hears it.
    pub(crate) fn transcribe(&mut self, samples: &[f32]) -> Result<String> {
        let answer = self.send(samples, Format::Text)?;
        Ok(finish_text(
            answer.text.trim().to_owned(),
            self.prefers_traditional_chinese(),
        ))
    }

    /// The clip's text with OpenRouter's own segment and word times.
    ///
    /// Word times need OpenRouter's aligner, which knows only some languages:
    /// a clip in any other (Indonesian, for one) is refused with HTTP 400.
    /// That clip is sent again for segment times alone, and Annotate spreads
    /// each segment's words over it, as it does for a model without words.
    pub(crate) fn transcribe_timed(&mut self, samples: &[f32]) -> Result<Transcript> {
        let answer = match self.send(samples, Format::Verbose) {
            Err(error) if refused_word_times(&error) => {
                tracing::info!(
                    "OpenRouter has no word times for this clip; asking for segment times"
                );
                self.send(samples, Format::Segments)?
            }
            answer => answer?,
        };
        let transcript = answer.with_segments();
        Ok(finish_transcript(
            transcript,
            self.prefers_traditional_chinese(),
        ))
    }

    /// [`Self::transcribe_timed`] in `language` for this request only (Labs ›
    /// Transcribe meetings again).
    pub(crate) fn transcribe_timed_in(
        &mut self,
        samples: &[f32],
        language: &str,
    ) -> Result<Transcript> {
        let saved = std::mem::replace(&mut self.selection.language, language.to_owned());
        let result = self.transcribe_timed(samples);
        self.selection.language = saved;
        result
    }

    /// Auto leaves the language to OpenRouter, so English and Chinese can share
    /// one clip. The person's preferred locales choose only the Chinese
    /// script afterwards; they never constrain what OpenRouter listens for.
    fn prefers_traditional_chinese(&self) -> bool {
        matches!(self.selection.language.as_str(), AUTO_LANGUAGE | "zh")
            && crate::desktop::i18n::prefers_traditional_chinese()
    }

    /// The request: one whole clip, as a streamed WAV file in a multipart
    /// body, with the fields OpenRouter reads beside it.
    fn send(&self, samples: &[f32], format: Format) -> Result<Answer> {
        if samples.is_empty() {
            bail!("there is no audio to transcribe");
        }
        if canceled() {
            bail!("the transcription was abandoned");
        }
        let language = self.language();
        let prompt = crate::dictation::vocabulary::transcription_prompt(PROMPT_CHARS);
        let mut body = Multipart::new(format, language, prompt, samples)?;
        let agent = crate::net::agent(ENDPOINT, |config| {
            config
                .https_only(true)
                // The answer's own status decides what happened, so a
                // rejected request can say what OpenRouter said.
                .http_status_as_error(false)
                .timeout_global(Some(TIMEOUT))
        });
        let response = agent
            .post(ENDPOINT)
            .header("Authorization", format!("Bearer {}", self.key))
            .header("X-Title", APP_TITLE)
            .header("Content-Type", body.content_type())
            .send(ureq::SendBody::from_reader(&mut body))
            .map_err(|error| eyre!(crate::net::unreachable(ENDPOINT, &error)))?;
        let status = response.status().as_u16();
        let mut response = response;
        let answer = response
            .body_mut()
            .with_config()
            .limit(MAX_ANSWER_BYTES)
            .read_to_string()
            .wrap_err("OpenRouter's answer could not be read")?;
        if !(200..300).contains(&status) {
            return Err(Refused {
                status,
                reason: failure(status, &answer),
            }
            .into());
        }
        serde_json::from_str(&answer).wrap_err("OpenRouter's answer could not be read")
    }

    /// The language to ask OpenRouter for, as the model's own hint: `None` under
    /// Auto, where OpenRouter hears the language itself.
    fn language(&self) -> Option<&str> {
        let definition = crate::transcription::models::definition(self.selection.model);
        definition.runtime_language_hint(&self.selection.language)
    }
}

/// The answer in the person's Chinese script, with English left alone.
fn finish_text(text: String, traditional_chinese: bool) -> String {
    if traditional_chinese {
        crate::desktop::i18n::traditional_chinese_text(&text)
    } else {
        text
    }
}

/// Every part of a timed answer in the same script as its text.
fn finish_transcript(mut transcript: Transcript, traditional_chinese: bool) -> Transcript {
    if !traditional_chinese {
        return transcript;
    }
    transcript.text = crate::desktop::i18n::traditional_chinese_text(&transcript.text);
    for span in transcript.segments.iter_mut().chain(&mut transcript.words) {
        span.text = crate::desktop::i18n::traditional_chinese_text(&span.text);
    }
    transcript
}

/// Whether this run's job was abandoned, so a request never starts after it.
fn canceled() -> bool {
    crate::transcription::gguf_session::job_cancel().is_some_and(|cancel| cancel.is_cancelled())
}

/// What the request asks OpenRouter for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Format {
    /// The text alone, the fastest answer.
    Text,
    /// The text with OpenRouter's word and segment times.
    Verbose,
    /// The text with OpenRouter's segment times alone, for a clip whose
    /// language its word aligner does not know.
    Segments,
}

impl Format {
    /// The `response_format` field's value.
    fn response_format(self) -> &'static str {
        match self {
            Self::Text => "json",
            Self::Verbose | Self::Segments => "verbose_json",
        }
    }

    /// The `timestamp_granularities[]` values the request asks for.
    fn granularities(self) -> &'static [&'static str] {
        match self {
            Self::Text => &[],
            Self::Verbose => &["word", "segment"],
            Self::Segments => &["segment"],
        }
    }
}

/// OpenRouter answered, but not with a transcript.
#[derive(Debug)]
struct Refused {
    status: u16,
    /// Why, in a person's words ([`failure`]).
    reason: String,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.reason)
    }
}

impl std::error::Error for Refused {}

/// Whether a request for word times was refused as invalid, as OpenRouter
/// refuses a clip in a language its word aligner does not know.
fn refused_word_times(error: &color_eyre::Report) -> bool {
    error
        .downcast_ref::<Refused>()
        .is_some_and(|refused| refused.status == 400)
}

/// OpenRouter's answer, as the fields Hex reads.
#[derive(Debug, Deserialize)]
struct Answer {
    #[serde(default)]
    text: String,
    #[serde(default)]
    segments: Vec<Segment>,
    #[serde(default)]
    words: Vec<Word>,
}

impl Answer {
    /// The text with OpenRouter's own segment and word times, trimmed as
    /// Hex's segments are.
    fn with_segments(self) -> Transcript {
        Transcript {
            text: self.text.trim().to_owned(),
            segments: self
                .segments
                .into_iter()
                .filter_map(|segment| {
                    let text = segment.text.trim().to_owned();
                    (!text.is_empty()).then_some(TranscriptSegment {
                        start_ms: milliseconds(segment.start),
                        end_ms: milliseconds(segment.end),
                        text,
                    })
                })
                .collect(),
            words: self
                .words
                .into_iter()
                .filter_map(|word| {
                    let text = word.word.trim().to_owned();
                    (!text.is_empty()).then_some(TranscriptSegment {
                        start_ms: milliseconds(word.start),
                        end_ms: milliseconds(word.end),
                        text,
                    })
                })
                .collect(),
        }
    }
}

/// OpenRouter's seconds as Hex's milliseconds.
fn milliseconds(seconds: f64) -> i64 {
    (seconds * 1000.0).round() as i64
}

/// One of OpenRouter's segments.
#[derive(Debug, Deserialize)]
struct Segment {
    /// The segment's start, in seconds.
    start: f64,
    /// The segment's end, in seconds.
    end: f64,
    text: String,
}

/// One of OpenRouter's words.
#[derive(Debug, Deserialize)]
struct Word {
    word: String,
    /// The word's start, in seconds.
    start: f64,
    /// The word's end, in seconds.
    end: f64,
}

/// Why a request failed, in a person's words.
fn failure(status: u16, answer: &str) -> String {
    let message = serde_json::from_str::<Failure>(answer)
        .ok()
        .and_then(|failure| failure.error.message)
        .filter(|message| !message.is_empty());
    match status {
        400 => format!(
            "OpenRouter refused the request{}",
            message
                .map(|message| format!(": {message}"))
                .unwrap_or_default()
        ),
        401 | 403 => "OpenRouter rejected the API key".to_owned(),
        402 => "the OpenRouter account has no credits left".to_owned(),
        413 => "the clip is larger than OpenRouter accepts".to_owned(),
        429 => "OpenRouter is rate limiting this API key".to_owned(),
        _ => format!(
            "OpenRouter's service answered HTTP {status}{}",
            message
                .map(|message| format!(": {message}"))
                .unwrap_or_default()
        ),
    }
}

/// OpenRouter's error body.
#[derive(Debug, Deserialize)]
struct Failure {
    error: FailureBody,
}

/// The error inside it.
#[derive(Debug, Deserialize)]
struct FailureBody {
    #[serde(default)]
    message: Option<String>,
}

/// The multipart body OpenRouter reads: the fields, then the WAV file, then the
/// closing boundary. The WAV is written as the body is read, so the clip is
/// never held twice.
struct Multipart<'a> {
    boundary: String,
    preamble: Vec<u8>,
    wav: WavStream<'a>,
    epilogue: Vec<u8>,
    stage: Stage,
}

/// Which part of the body the next read comes from.
enum Stage {
    Preamble,
    Wav,
    Epilogue,
    Done,
}

impl<'a> Multipart<'a> {
    /// The body for one request: the fields OpenRouter reads, then the clip.
    fn new(
        format: Format,
        language: Option<&str>,
        prompt: Option<String>,
        samples: &'a [f32],
    ) -> Result<Self> {
        let boundary = boundary();
        let mut preamble = Vec::new();
        field(&mut preamble, &boundary, "model", MODEL);
        field(
            &mut preamble,
            &boundary,
            "response_format",
            format.response_format(),
        );
        for granularity in format.granularities() {
            field(
                &mut preamble,
                &boundary,
                "timestamp_granularities[]",
                granularity,
            );
        }
        if let Some(language) = language {
            field(&mut preamble, &boundary, "language", language);
        }
        if let Some(prompt) = prompt {
            field(&mut preamble, &boundary, "prompt", &prompt);
        }
        preamble.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"audio.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
            )
            .as_bytes(),
        );
        // A multipart boundary begins after CRLF. Without it the closing
        // marker touches the PCM bytes and OpenRouter rejects timed requests with
        // `unexpected EOF` instead of reading the clip.
        let epilogue = format!("\r\n--{boundary}--\r\n").into_bytes();
        Ok(Self {
            boundary,
            preamble,
            wav: WavStream::new(samples)?,
            epilogue,
            stage: Stage::Preamble,
        })
    }

    /// The `Content-Type` header the body needs.
    fn content_type(&self) -> String {
        format!("multipart/form-data; boundary={}", self.boundary)
    }
}

/// One form field, as the body carries it.
fn field(body: &mut Vec<u8>, boundary: &str, name: &str, value: &str) {
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        )
        .as_bytes(),
    );
}

/// A boundary no other request shares.
fn boundary() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("----hexopenrouter{:x}{:x}", std::process::id(), count)
}

impl Read for Multipart<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        // The body is read as the request goes out, so an abandoned job stops
        // the upload instead of sending the rest of the clip for nothing.
        if canceled() {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "the transcription was abandoned",
            ));
        }
        loop {
            match self.stage {
                Stage::Preamble => {
                    if self.preamble.is_empty() {
                        self.stage = Stage::Wav;
                        continue;
                    }
                    let count = buf.len().min(self.preamble.len());
                    buf[..count].copy_from_slice(&self.preamble[..count]);
                    self.preamble.drain(..count);
                    return Ok(count);
                }
                Stage::Wav => {
                    let count = self.wav.read(buf)?;
                    if count == 0 {
                        self.stage = Stage::Epilogue;
                        continue;
                    }
                    return Ok(count);
                }
                Stage::Epilogue => {
                    if self.epilogue.is_empty() {
                        self.stage = Stage::Done;
                        return Ok(0);
                    }
                    let count = buf.len().min(self.epilogue.len());
                    buf[..count].copy_from_slice(&self.epilogue[..count]);
                    self.epilogue.drain(..count);
                    return Ok(count);
                }
                Stage::Done => return Ok(0),
            }
        }
    }
}

/// The clip as a WAV file, written as the request body reads it: the header,
/// then 16-bit little-endian samples a chunk at a time.
struct WavStream<'a> {
    samples: &'a [f32],
    index: usize,
    header: [u8; 44],
    header_read: usize,
    chunk: [u8; CHUNK],
    chunk_len: usize,
    chunk_read: usize,
}

impl<'a> WavStream<'a> {
    /// The header and the samples of `samples`, as 16 kHz mono PCM.
    fn new(samples: &'a [f32]) -> Result<Self> {
        let bytes = samples
            .len()
            .checked_mul(2)
            .ok_or_else(|| eyre!("the clip is too long to send"))?;
        let length = u32::try_from(bytes).map_err(|_| eyre!("the clip is too long to send"))?;
        let mut header = [0u8; 44];
        header[0..4].copy_from_slice(b"RIFF");
        header[4..8].copy_from_slice(&(36u32 + length).to_le_bytes());
        header[8..12].copy_from_slice(b"WAVE");
        header[12..16].copy_from_slice(b"fmt ");
        header[16..20].copy_from_slice(&16u32.to_le_bytes());
        // PCM, one channel, 16 kHz, 16 bits.
        header[20..22].copy_from_slice(&1u16.to_le_bytes());
        header[22..24].copy_from_slice(&1u16.to_le_bytes());
        header[24..28].copy_from_slice(&16_000u32.to_le_bytes());
        header[28..32].copy_from_slice(&32_000u32.to_le_bytes());
        header[32..34].copy_from_slice(&2u16.to_le_bytes());
        header[34..36].copy_from_slice(&16u16.to_le_bytes());
        header[36..40].copy_from_slice(b"data");
        header[40..44].copy_from_slice(&length.to_le_bytes());
        Ok(Self {
            samples,
            index: 0,
            header,
            header_read: 0,
            chunk: [0; CHUNK],
            chunk_len: 0,
            chunk_read: 0,
        })
    }

    /// The next chunk of samples, as 16-bit little-endian PCM.
    fn fill(&mut self) {
        let count = (self.samples.len() - self.index).min(CHUNK / 2);
        for offset in 0..count {
            let sample = self.samples[self.index + offset].clamp(-1.0, 1.0);
            let value = (sample * f32::from(i16::MAX)).round() as i16;
            self.chunk[offset * 2..offset * 2 + 2].copy_from_slice(&value.to_le_bytes());
        }
        self.chunk_len = count * 2;
        self.chunk_read = 0;
        self.index += count;
    }
}

impl Read for WavStream<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            if self.header_read < self.header.len() {
                let count = buf.len().min(self.header.len() - self.header_read);
                buf[..count]
                    .copy_from_slice(&self.header[self.header_read..self.header_read + count]);
                self.header_read += count;
                return Ok(count);
            }
            if self.chunk_read < self.chunk_len {
                let count = buf.len().min(self.chunk_len - self.chunk_read);
                buf[..count].copy_from_slice(&self.chunk[self.chunk_read..self.chunk_read + count]);
                self.chunk_read += count;
                return Ok(count);
            }
            if self.index >= self.samples.len() {
                return Ok(0);
            }
            self.fill();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The body a request sends, as one buffer.
    fn body_bytes(
        format: Format,
        language: Option<&str>,
        prompt: Option<&str>,
        samples: &[f32],
    ) -> Vec<u8> {
        let mut body =
            Multipart::new(format, language, prompt.map(str::to_owned), samples).unwrap();
        let mut bytes = Vec::new();
        body.read_to_end(&mut bytes).unwrap();
        bytes
    }

    #[test]
    fn the_body_carries_the_fields_and_the_clip() {
        let samples = vec![0.0, 0.5, -0.5, 1.0];
        let bytes = body_bytes(Format::Text, Some("en"), Some("Hex, OpenCode"), &samples);

        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("name=\"model\""));
        assert!(text.contains(MODEL));
        assert!(text.contains("name=\"response_format\""));
        assert!(text.contains("name=\"language\""));
        assert!(text.contains("name=\"prompt\""));
        assert!(text.contains("Hex, OpenCode"));
        assert!(text.contains("filename=\"audio.wav\""));
        assert!(text.contains("Content-Type: audio/wav"));
        assert!(text.ends_with("--\r\n"));
    }

    /// The closing boundary is a new MIME delimiter, not bytes appended to
    /// the audio. OpenRouter's timed-transcription parser rejects the request when
    /// this CRLF is missing.
    #[test]
    fn the_closing_boundary_is_separate_from_the_audio() {
        let samples = vec![0.25; 4];
        let bytes = body_bytes(Format::Verbose, Some("en"), None, &samples);
        let start = bytes
            .windows(4)
            .position(|window| window == b"RIFF")
            .expect("the body carries a RIFF header");
        let data_end = start + 44 + samples.len() * 2;
        assert_eq!(&bytes[data_end..data_end + 4], b"\r\n--");
        assert!(bytes.ends_with(b"--\r\n"));
    }

    #[test]
    fn the_clip_is_a_16_khz_mono_wav_file() {
        let samples = vec![0.0; 16_000];
        let bytes = body_bytes(Format::Text, None, None, &samples);

        let start = bytes
            .windows(4)
            .position(|window| window == b"RIFF")
            .expect("the body carries a RIFF header");
        let wav = &bytes[start..];
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(u16::from_le_bytes([wav[20], wav[21]]), 1, "PCM");
        assert_eq!(u16::from_le_bytes([wav[22], wav[23]]), 1, "one channel");
        assert_eq!(
            u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]),
            16_000
        );
        assert_eq!(
            u32::from_le_bytes([wav[28], wav[29], wav[30], wav[31]]),
            32_000,
            "16-bit mono at 16 kHz"
        );
        assert_eq!(u16::from_le_bytes([wav[34], wav[35]]), 16, "16 bits");
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(
            u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]),
            32_000,
            "one second of samples"
        );
    }

    #[test]
    fn the_samples_are_16_bit_little_endian_pcm() {
        let samples = vec![0.0, 1.0, -1.0, 0.25];
        let mut wav = WavStream::new(&samples).unwrap();
        let mut bytes = Vec::new();
        wav.read_to_end(&mut bytes).unwrap();

        let data = &bytes[44..];
        assert_eq!(data.len(), 8);
        assert_eq!(i16::from_le_bytes([data[0], data[1]]), 0);
        assert_eq!(i16::from_le_bytes([data[2], data[3]]), i16::MAX);
        assert_eq!(i16::from_le_bytes([data[4], data[5]]), -i16::MAX);
        // A quarter of full scale, rounded to the nearest 16-bit step.
        assert_eq!(
            i16::from_le_bytes([data[6], data[7]]),
            (0.25 * f32::from(i16::MAX)).round() as i16
        );
    }

    #[test]
    fn a_clip_longer_than_the_header_is_written_in_chunks() {
        let samples = vec![0.25; 100_000];
        let mut wav = WavStream::new(&samples).unwrap();
        let mut bytes = Vec::new();
        wav.read_to_end(&mut bytes).unwrap();

        assert_eq!(bytes.len(), 44 + samples.len() * 2);
    }

    #[test]
    fn the_body_streams_the_clip_without_holding_it_twice() {
        let samples = vec![0.1; 50_000];
        let mut body = Multipart::new(Format::Text, None, None, &samples).unwrap();
        let mut bytes = Vec::new();
        let mut buffer = [0u8; 1024];
        let mut reads = 0;
        loop {
            let count = body.read(&mut buffer).unwrap();
            if count == 0 {
                break;
            }
            reads += 1;
            bytes.extend_from_slice(&buffer[..count]);
        }

        assert!(reads > 1, "the body arrives in pieces");
        assert!(bytes.windows(4).any(|window| window == b"data"));
    }

    #[test]
    fn a_verbose_request_asks_for_segment_times() {
        let bytes = body_bytes(Format::Verbose, None, None, &[0.0; 16]);
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("name=\"response_format\""));
        assert!(text.contains("verbose_json"));
        assert!(text.contains("name=\"timestamp_granularities[]\""));
        assert!(text.contains("segment"));
    }

    #[test]
    fn a_segments_request_asks_for_segment_times_alone() {
        let bytes = body_bytes(Format::Segments, None, None, &[0.0; 16]);
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("verbose_json"));
        assert_eq!(
            text.matches("name=\"timestamp_granularities[]\"").count(),
            1
        );
        assert!(text.contains("\r\n\r\nsegment\r\n"));
        assert!(!text.contains("\r\n\r\nword\r\n"));
    }

    #[test]
    fn only_an_invalid_request_is_sent_again_for_segment_times() {
        let refused = |status| {
            color_eyre::Report::from(Refused {
                status,
                reason: failure(status, ""),
            })
        };
        assert!(refused_word_times(&refused(400)));
        assert!(!refused_word_times(&refused(401)));
        assert!(!refused_word_times(&refused(402)));
        assert!(!refused_word_times(&eyre!("the network is down")));
        assert_eq!(
            refused(402).to_string(),
            "the OpenRouter account has no credits left"
        );
    }

    #[test]
    fn a_failed_request_says_what_openrouter_said() {
        let answer = r#"{"error":{"message":"Invalid API Key","type":"invalid_request_error"}}"#;
        assert_eq!(failure(401, answer), "OpenRouter rejected the API key");
        assert_eq!(
            failure(429, answer),
            "OpenRouter is rate limiting this API key"
        );
        assert_eq!(
            failure(413, answer),
            "the clip is larger than OpenRouter accepts"
        );
        assert!(
            failure(400, answer).contains("Invalid API Key"),
            "a refused request carries OpenRouter's own reason"
        );
        assert!(failure(500, answer).contains("HTTP 500"));
    }

    #[test]
    fn the_answer_carries_openrouters_own_segment_times() {
        let answer: Answer = serde_json::from_str(
            r#"{"text":" Hello world.","segments":[{"start":0.0,"end":1.5,"text":" Hello world."},{"start":1.5,"end":2.0,"text":" "}]}"#,
        )
        .unwrap();

        let transcript = answer.with_segments();
        assert_eq!(transcript.text, "Hello world.");
        assert_eq!(transcript.segments.len(), 1, "an empty segment is left out");
        assert_eq!(transcript.segments[0].start_ms, 0);
        assert_eq!(transcript.segments[0].end_ms, 1_500);
        assert_eq!(transcript.segments[0].text, "Hello world.");
    }

    /// Bilingual detection stays with OpenRouter; afterwards a Traditional
    /// Chinese preference changes the Chinese script, never the English.
    #[test]
    fn a_traditional_preference_keeps_english_and_traditionalizes_chinese() {
        let answer = Answer {
            text: "I would like to schedule a meeting tomorrow. 我们明天下午三点在台北开会,然后一起检查这份报告。".into(),
            segments: vec![Segment {
                start: 0.0,
                end: 7.86,
                text: "I would like to schedule a meeting tomorrow. 我们明天下午三点在台北开会,然后一起检查这份报告。".into(),
            }],
            words: Vec::new(),
        };
        let mut transcript = answer.with_segments();
        transcript.words = transcript.segments.clone();
        let transcript = finish_transcript(transcript, true);
        let expected = "I would like to schedule a meeting tomorrow. 我們明天下午三點在台北開會,然後一起檢查這份報告。";
        assert_eq!(transcript.text, expected);
        for span in transcript.segments.iter().chain(&transcript.words) {
            assert_eq!(span.text, expected);
        }
        assert_eq!(
            finish_text("English and 简体中文".into(), false),
            "English and 简体中文"
        );
        assert_eq!(
            finish_text("“English” and 简体中文".into(), true),
            "“English” and 簡體中文",
            "English punctuation is not Taiwanese interface punctuation"
        );
    }

    #[test]
    fn every_request_has_its_own_boundary() {
        let first = boundary();
        let second = boundary();
        assert_ne!(first, second);
    }

    #[test]
    fn an_abandoned_job_stops_the_upload() {
        let cancel = transcribe_cpp::CancelToken::new();
        cancel.cancel();
        let error = crate::transcription::gguf_session::with_job_cancel(&cancel, || {
            let mut body = Multipart::new(Format::Text, None, None, &[0.0; 16]).unwrap();
            let mut buffer = [0u8; 64];
            body.read(&mut buffer).unwrap_err()
        });
        assert_eq!(error.kind(), io::ErrorKind::Interrupted);
    }
}
