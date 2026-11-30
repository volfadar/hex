//! The local model that answers when a cloud model cannot.
//!
//! A cloud model keeps no weights on this computer, so a request that
//! fails — no key, no network, Groq's service down — has nothing to answer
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
    // The local model this person used before the cloud one.
    if let Ok(settings) = crate::app_settings::AppSettings::read()
        && let Some(selection) = settings
            .transcription_recents
            .iter()
            .rev()
            .find(|selection| installed_local(selection))
    {
        return Some(selection.clone());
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
            model: TranscriptionModelId::GroqWhisperLargeV3Turbo,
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
}
