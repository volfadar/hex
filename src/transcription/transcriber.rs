//! The speech model a Linux or Windows listener holds: a local GGUF model,
//! or Groq's hosted Whisper, which transcribes the clip in the cloud.
//!
//! Both kinds answer the same calls, so the dictation engine, the local
//! API, and the meetings worker do not care which one is loaded. A cloud
//! model has no weights, no live stream, and no device: it sends the clip
//! to Groq and waits for the answer.

use std::sync::atomic::AtomicBool;

use color_eyre::eyre::{Result, eyre};

use crate::transcription::groq::GroqTranscriber;
use crate::transcription::local_transcriber::{LocalTranscriber, TimedSpan};
use crate::transcription::models::{TranscriptionModelId, TranscriptionSelection};
use crate::transcription::transcript::{TimestampLevel, Transcript};

/// The model a listener holds.
pub(crate) enum Transcriber {
    /// A GGUF model on this computer. It is boxed: its weights and session
    /// make it much larger than a cloud model, and the enum travels by value
    /// between the engine, the listener, and the local API.
    Gguf(Box<LocalTranscriber>),
    /// Groq's hosted Whisper.
    Groq(GroqTranscriber),
}

impl Transcriber {
    /// Loads and prewarms `selection` where Settings › Speech engine says.
    pub(crate) fn load(selection: &TranscriptionSelection) -> Result<Self> {
        if is_cloud(selection) {
            return groq(selection).map(Self::Groq);
        }
        LocalTranscriber::load(selection).map(|model| Self::Gguf(Box::new(model)))
    }

    /// [`Self::load`], with a cancel flag for a load in progress.
    pub(crate) fn load_cancellable(
        selection: &TranscriptionSelection,
        canceled: &AtomicBool,
    ) -> Result<Self> {
        if is_cloud(selection) {
            return groq(selection).map(Self::Groq);
        }
        LocalTranscriber::load_cancellable(selection, canceled)
            .map(|model| Self::Gguf(Box::new(model)))
    }

    /// The local model that answers when the cloud model cannot, loaded now:
    /// the local model this person used before the cloud one, when it is
    /// still installed, else one Settings recommends for the same language.
    fn load_local(cloud: &TranscriptionSelection) -> Result<Box<LocalTranscriber>> {
        let selection = crate::transcription::fallback::local_fallback(cloud).ok_or_else(|| {
            eyre!("no local speech model is installed to answer for the cloud one")
        })?;
        LocalTranscriber::load(&selection).map(Box::new)
    }

    /// Whether this model is the one `selection` names.
    pub(crate) fn matches_selection(&self, selection: &TranscriptionSelection) -> bool {
        match self {
            Self::Gguf(model) => model.matches_selection(selection),
            Self::Groq(model) => model.matches_selection(selection),
        }
    }

    /// The selection this model was loaded for.
    pub(crate) fn selection(&self) -> Option<&TranscriptionSelection> {
        match self {
            Self::Gguf(model) => model.gguf_selection(),
            Self::Groq(model) => Some(model.selection()),
        }
    }

    /// The selection this model was loaded for, when it is a GGUF model.
    pub(crate) fn gguf_selection(&self) -> Option<&TranscriptionSelection> {
        match self {
            Self::Gguf(model) => model.gguf_selection(),
            Self::Groq(_) => None,
        }
    }

    /// The model this transcriber was loaded for.
    pub(crate) fn model_id(&self) -> TranscriptionModelId {
        match self {
            Self::Gguf(model) => model.model_id(),
            Self::Groq(_) => TranscriptionModelId::GroqWhisperLargeV3Turbo,
        }
    }

    /// Brings an idle model's weights back before audio arrives. A cloud
    /// model has none.
    pub(crate) fn prewarm(&mut self) -> Result<()> {
        match self {
            Self::Gguf(model) => model.prewarm(),
            Self::Groq(_) => Ok(()),
        }
    }

    /// Transcribes a complete 16 kHz clip.
    ///
    /// A cloud model that cannot answer falls back to the local model that
    /// is already installed: a failed request would otherwise lose the
    /// dictation, and the local model is right there.
    pub(crate) fn transcribe(&mut self, samples: &[f32]) -> Result<String> {
        let mut cloud = None;
        let result = match self {
            Self::Gguf(model) => model.transcribe(samples),
            Self::Groq(model) => {
                cloud = Some(model.selection().clone());
                model.transcribe(samples)
            }
        };
        let Some(selection) = cloud else {
            return result;
        };
        match result {
            Ok(text) => Ok(text),
            Err(error) => {
                tracing::warn!(%error, "the cloud model could not answer; the local model will");
                let mut local = match Self::load_local(&selection) {
                    Ok(local) => local,
                    Err(load) => {
                        tracing::warn!(%load, "the local model could not be loaded");
                        return Err(error);
                    }
                };
                local.transcribe(samples)
            }
        }
    }

    /// A whole clip as a dictation run transcribes it, padded as a local
    /// model's clip is.
    ///
    /// A cloud model that cannot answer falls back to the local model that
    /// is already installed, as [`Self::transcribe`] does.
    pub(crate) fn transcribe_clip(&mut self, samples: Vec<f32>) -> Result<String> {
        let mut cloud = None;
        let result = match self {
            Self::Gguf(model) => return model.transcribe_clip(samples),
            Self::Groq(model) => {
                cloud = Some(model.selection().clone());
                model.transcribe(&samples)
            }
        };
        let Some(selection) = cloud else {
            return result;
        };
        match result {
            Ok(text) => Ok(text),
            Err(error) => {
                tracing::warn!(%error, "the cloud model could not answer; the local model will");
                let mut local = match Self::load_local(&selection) {
                    Ok(local) => local,
                    Err(load) => {
                        tracing::warn!(%load, "the local model could not be loaded");
                        return Err(error);
                    }
                };
                local.transcribe_clip(samples)
            }
        }
    }

    /// A complete clip with its own native timings.
    ///
    /// A cloud model that cannot answer falls back to the local model that
    /// is already installed, as [`Self::transcribe`] does.
    pub(crate) fn transcribe_timed(&mut self, samples: Vec<f32>) -> Result<Transcript> {
        let mut cloud = None;
        let result = match self {
            Self::Gguf(model) => return model.transcribe_timed(samples),
            Self::Groq(model) => {
                cloud = Some(model.selection().clone());
                model.transcribe_timed(&samples)
            }
        };
        let Some(selection) = cloud else {
            return result;
        };
        match result {
            Ok(transcript) => Ok(transcript),
            Err(error) => {
                tracing::warn!(%error, "the cloud model could not answer; the local model will");
                let mut local = match Self::load_local(&selection) {
                    Ok(local) => local,
                    Err(load) => {
                        tracing::warn!(%load, "the local model could not be loaded");
                        return Err(error);
                    }
                };
                local.transcribe_timed(samples)
            }
        }
    }

    /// One meeting chunk with segment and word timings.
    ///
    /// A cloud model that cannot answer falls back to the local model that
    /// is already installed, as [`Self::transcribe`] does.
    pub(crate) fn transcribe_segments(&mut self, samples: Vec<f32>) -> Result<Transcript> {
        let mut cloud = None;
        let result = match self {
            Self::Gguf(model) => return model.transcribe_segments(samples),
            Self::Groq(model) => {
                cloud = Some(model.selection().clone());
                model.transcribe_timed(&samples)
            }
        };
        let Some(selection) = cloud else {
            return result;
        };
        match result {
            Ok(transcript) => Ok(transcript),
            Err(error) => {
                tracing::warn!(%error, "the cloud model could not answer; the local model will");
                let mut local = match Self::load_local(&selection) {
                    Ok(local) => local,
                    Err(load) => {
                        tracing::warn!(%load, "the local model could not be loaded");
                        return Err(error);
                    }
                };
                local.transcribe_segments(samples)
            }
        }
    }

    /// Text and word times (ms from the clip's start) for a capture. A model
    /// without word times gives its segments instead.
    ///
    /// A cloud model that cannot answer falls back to the local model that
    /// is already installed, as [`Self::transcribe`] does.
    pub(crate) fn transcribe_words(&mut self, samples: &[f32]) -> Result<(String, Vec<TimedSpan>)> {
        let mut cloud = None;
        let result = match self {
            Self::Gguf(model) => model.transcribe_words(samples),
            Self::Groq(model) => {
                cloud = Some(model.selection().clone());
                let transcript = model.transcribe_timed(samples)?;
                let spans = if transcript.words.is_empty() {
                    transcript.segments
                } else {
                    transcript.words
                };
                let words = spans
                    .into_iter()
                    .map(|word| (word.start_ms, word.end_ms, word.text))
                    .collect();
                Ok((transcript.text, words))
            }
        };
        let Some(selection) = cloud else {
            return result;
        };
        match result {
            Ok(words) => Ok(words),
            Err(error) => {
                tracing::warn!(%error, "the cloud model could not answer; the local model will");
                let mut local = match Self::load_local(&selection) {
                    Ok(local) => local,
                    Err(load) => {
                        tracing::warn!(%load, "the local model could not be loaded");
                        return Err(error);
                    }
                };
                local.transcribe_words(samples)
            }
        }
    }

    /// The finest native timings this model gives.
    pub(crate) fn timestamps(&self) -> TimestampLevel {
        match self {
            Self::Gguf(model) => model.timestamps(),
            Self::Groq(model) => model.timestamps(),
        }
    }

    /// Where this model runs, for `hex status` and Settings.
    pub(crate) fn backend(&self) -> Option<&crate::transcription::SpeechBackend> {
        match self {
            Self::Gguf(model) => Some(model.backend()),
            Self::Groq(_) => None,
        }
    }

    /// The out-of-memory fallback this model took, for the dictation engine
    /// to publish in Settings (#1984). `None` on a GPU.
    pub(crate) fn out_of_memory(&self) -> Option<&crate::transcription::gpu_health::Failure> {
        match self {
            Self::Gguf(model) => model.out_of_memory(),
            Self::Groq(_) => None,
        }
    }

    /// Where this model runs, as a person reads it.
    pub(crate) fn device_label(&self) -> &str {
        match self {
            Self::Gguf(model) => model.device_label(),
            Self::Groq(_) => "Groq (cloud)",
        }
    }

    /// The GPU had no room for this model beside the running one.
    pub(crate) fn gpu_full(&self) -> bool {
        match self {
            Self::Gguf(model) => model.gpu_full(),
            Self::Groq(_) => false,
        }
    }

    /// The device setting this model loaded for.
    pub(crate) fn preference(&self) -> crate::app_settings::TranscriptionDevice {
        match self {
            Self::Gguf(model) => model.preference(),
            // A cloud model runs nowhere near this computer's GPU.
            Self::Groq(_) => crate::app_settings::TranscriptionDevice::Auto,
        }
    }

    /// Stream options of the warm model, when it can stream on its device.
    pub(crate) fn stream_options(&self) -> Option<&transcribe_cpp::StreamOptions> {
        match self {
            Self::Gguf(model) => model.stream_options(),
            Self::Groq(_) => None,
        }
    }

    /// Re-probes the live stream when Labs › Faster live text or an env
    /// override changed, so the next capture streams with it.
    pub(crate) fn refresh_stream(&mut self) {
        match self {
            Self::Gguf(model) => model.refresh_stream(),
            Self::Groq(_) => {}
        }
    }

    /// Silence a live stream of the warm model hears before it finalizes.
    pub(crate) fn stream_trailing_silence(&self) -> usize {
        match self {
            Self::Gguf(model) => model.stream_trailing_silence(),
            Self::Groq(_) => 0,
        }
    }

    /// Whether a live stream of the warm model must end its text with closing
    /// sentence punctuation before it is trusted.
    pub(crate) fn stream_requires_closing_mark(&self) -> bool {
        match self {
            Self::Gguf(model) => model.stream_requires_closing_mark(),
            Self::Groq(_) => false,
        }
    }

    /// Whether the warm model streams with Parakeet's buffered chunk menus.
    pub(crate) fn streams_buffered_parakeet(&mut self) -> bool {
        match self {
            Self::Gguf(model) => model.streams_buffered_parakeet(),
            Self::Groq(_) => false,
        }
    }

    /// Opens a live stream. Only a local model streams: a cloud model waits
    /// for the whole clip.
    pub(crate) fn with_stream<R>(
        &mut self,
        stream_options: &transcribe_cpp::StreamOptions,
        cancel: &transcribe_cpp::CancelToken,
        drive: impl FnOnce(&mut transcribe_cpp::Stream<'_>) -> R,
    ) -> transcribe_cpp::Result<R> {
        match self {
            Self::Gguf(model) => model.with_stream(stream_options, cancel, drive),
            Self::Groq(_) => Err(transcribe_cpp::Error::NotImplemented(
                "a cloud speech model cannot stream".into(),
            )),
        }
    }
}

/// Whether `selection` names a model that runs in the cloud.
fn is_cloud(selection: &TranscriptionSelection) -> bool {
    crate::transcription::models::definition(selection.model)
        .runtime
        .is_cloud()
}

/// Groq's hosted Whisper. A cloud model has no weights to load, but it still
/// needs a known, available selection: its Labs toggle off refuses it.
fn groq(selection: &TranscriptionSelection) -> Result<GroqTranscriber> {
    crate::transcription::models::validate(selection)?;
    GroqTranscriber::load(selection)
}
