//! The text of each notice.

use super::i18n::t;
use crate::notices::{Notice, NoticeCode};

/// Title and explanation. Without an explanation, the notice's detail is shown.
pub fn text(notice: &Notice) -> (&'static str, Option<String>) {
    let (title, explanation) = match notice.code {
        NoticeCode::TranscriptionFailed => (t("errors.transcriptionFailedTitle"), None),
        NoticeCode::PasteFailed => (t("errors.pasteFailedTitle"), Some(t("errors.pasteFailed"))),
        NoticeCode::PasteBlockedElevated => (
            t("errors.pasteBlockedElevatedTitle"),
            Some(t("errors.pasteBlockedElevated")),
        ),
        NoticeCode::NoMicrophone => (
            t("errors.noInputDeviceTitle"),
            Some(t("errors.noInputDevice")),
        ),
        NoticeCode::MicrophoneSilent => (
            t("errors.microphoneSilentTitle"),
            Some(t("errors.microphoneSilent")),
        ),
        NoticeCode::MicPermissionDenied => (
            t("errors.micPermissionDeniedTitle"),
            Some(t("errors.micPermissionDenied.windows")),
        ),
        NoticeCode::RecordingFailed => (t("errors.recordingFailedTitle"), None),
        NoticeCode::ModelLoadFailed => (
            t("errors.modelLoadFailedTitle"),
            Some(t("errors.modelLoadFailed")),
        ),
        NoticeCode::NoModelSelected => (
            t("errors.noModelSelectedTitle"),
            Some(t("errors.noModelSelected")),
        ),
        NoticeCode::PostProcessFailed => (
            t("errors.postProcessFailedTitle"),
            Some(t("errors.postProcessFailed")),
        ),
        NoticeCode::FileTranscriptionFailed => (t("errors.fileTranscriptionFailedTitle"), None),
        NoticeCode::FilePostProcessFailed => (
            t("errors.filePostProcessFailedTitle"),
            Some(t("errors.filePostProcessFailed")),
        ),
    };
    (
        title,
        explanation
            .map(str::to_string)
            .or_else(|| notice.detail.clone()),
    )
}
