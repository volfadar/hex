//! The local model that answers when a cloud model cannot.
//!
//! A cloud model keeps no weights on this computer, so a request that
//! fails — no key, no network, OpenRouter's service down — has nothing to answer
//! with unless a local model is already installed. The fallback is the local
//! model this person used before the cloud one, when it is still installed;
//! otherwise a local model Settings recommends for the same language, when
//! one of those is installed too.
//!
//! Nothing is downloaded: a fallback that had to fetch a model would take
//! longer than the request that failed, and the person may have no network
//! at all.

use crate::transcription::models::{
    TranscriptionModelId, TranscriptionSelection, choices_for_runtime, definition, is_installed,
    validate_saved,
};

/// Whether `selection` names a model that runs in the cloud.
pub(crate) fn is_cloud(selection: &TranscriptionSelection) -> bool {
    definition(selection.model).runtime.is_cloud()
}

/// The local model that answers for `cloud` when its request fails.
///
/// `None` when no local model is installed: the caller then reports the
/// cloud failure as it is, rather than pretending it has a fallback.
pub(crate) fn local_fallback(cloud: &TranscriptionSelection) -> Option<TranscriptionSelection> {
    let recents = crate::app_settings::AppSettings::read()
        .ok()
        .map(|settings| settings.transcription_recents)
        .unwrap_or_default();
    // The local model this person used before the cloud one.
    if let Some(selection) = most_recent_local(&recents, installed_local) {
        return Some(selection);
    }
    // A local model for the same language, in the order Settings recommends.
    choices_for_runtime(&cloud.language)
        .into_iter()
        .map(|choice| {
            let model = choice.model.id;
            TranscriptionSelection {
                model,
                language: definition(model).language_for(&cloud.language).into(),
            }
        })
        .find(installed_local)
}

/// The local model this person used before the cloud one: the most recent
/// of their models that is installed, skipping the cloud model itself and
/// any model that is not there.
fn most_recent_local(
    recents: &[TranscriptionSelection],
    installed: impl Fn(&TranscriptionSelection) -> bool,
) -> Option<TranscriptionSelection> {
    recents
        .iter()
        .rev()
        .find(|selection| installed(selection))
        .cloned()
}

/// Whether `selection` names a local model that is installed and can run.
fn installed_local(selection: &TranscriptionSelection) -> bool {
    if is_cloud(selection) {
        return false;
    }
    if validate_saved(selection).is_err() {
        return false;
    }
    if let TranscriptionModelId::Custom(id) = selection.model
        && !crate::transcription::custom_models::usable(id)
    {
        return false;
    }
    is_installed(&definition(selection.model), &selection.language)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cloud selection, as the picker makes it.
    fn cloud() -> TranscriptionSelection {
        TranscriptionSelection {
            model: TranscriptionModelId::OpenRouterQwen3Asr17B,
            language: "en".into(),
        }
    }

    #[test]
    fn the_cloud_model_is_a_cloud_model() {
        assert!(is_cloud(&cloud()));
        assert!(!is_cloud(&TranscriptionSelection {
            model: TranscriptionModelId::ParakeetUnifiedEnglish,
            language: "en".into(),
        }));
    }

    #[test]
    fn a_cloud_model_is_never_its_own_fallback() {
        assert!(!installed_local(&cloud()));
    }

    /// The fallback is the local model this person used most recently, not
    /// the first one they ever picked: the recents run newest first.
    #[test]
    fn the_most_recent_local_model_is_the_fallback() {
        let parakeet = TranscriptionSelection {
            model: TranscriptionModelId::ParakeetUnifiedEnglish,
            language: "en".into(),
        };
        let whisper = TranscriptionSelection {
            model: TranscriptionModelId::WhisperLargeV3Turbo,
            language: "en".into(),
        };
        let recents = vec![whisper.clone(), parakeet.clone()];
        assert_eq!(
            most_recent_local(&recents, |selection| {
                selection.model == TranscriptionModelId::ParakeetUnifiedEnglish
            }),
            Some(parakeet)
        );
        assert_eq!(
            most_recent_local(&recents, |selection| {
                selection.model == TranscriptionModelId::WhisperLargeV3Turbo
            }),
            Some(whisper)
        );
    }

    /// A model that is not installed is not a fallback: the recents skip it
    /// and take the one that is.
    #[test]
    fn a_model_that_is_not_installed_is_skipped() {
        let missing = TranscriptionSelection {
            model: TranscriptionModelId::ParakeetUnifiedEnglish,
            language: "en".into(),
        };
        let present = TranscriptionSelection {
            model: TranscriptionModelId::WhisperLargeV3Turbo,
            language: "en".into(),
        };
        let recents = vec![present.clone(), missing];
        assert_eq!(
            most_recent_local(&recents, |selection| {
                selection.model == TranscriptionModelId::WhisperLargeV3Turbo
            }),
            Some(present)
        );
        assert_eq!(
            most_recent_local(&recents, |_| false),
            None,
            "no model is installed, so there is no fallback"
        );
    }
}
