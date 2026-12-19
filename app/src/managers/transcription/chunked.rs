//! Long-form chunked decoding, shared by a live recording and a batch clip:
//! both cut the same audio at the same pauses and decode it the same way.

use std::time::{Duration, Instant};

use log::info;
use transcribe_cpp::Transcript;

use super::{emit_stream_text, RunSetup, TranscriptionManager};
use crate::audio_toolkit::chunking::Chunker;
use crate::audio_toolkit::constants::WHISPER_SAMPLE_RATE;
use crate::engine_supervisor::{CancelMark, EngineError, LoadedInfo};
use crate::language_detection::Plan;
use crate::managers::audio::create_detector;
use crate::settings::{AppSettings, VadBackend};

/// How a chunked decode's runs are set up: known up front (a whole clip), or
/// once the first chunk's audio can pick the language (a live recording).
pub(super) enum ChunkSetup {
    Ready(Box<RunSetup>),
    Pending(Box<PendingSetup>),
}

/// What a chunked decode's setup is resolved from.
pub(super) struct PendingSetup {
    pub plan: Plan,
    pub info: LoadedInfo,
    pub settings: AppSettings,
}

impl ChunkSetup {
    /// The setup, resolving a pending one with `audio`.
    fn resolve(&mut self, tm: &TranscriptionManager, audio: &[f32]) -> &RunSetup {
        if let Self::Pending(pending) = self {
            let setup = tm.setup_for(&pending.info, &pending.settings, &pending.plan, audio);
            *self = Self::Ready(Box::new(setup));
        }
        match self {
            Self::Ready(setup) => setup,
            Self::Pending(_) => unreachable!("resolved above"),
        }
    }
}

/// Cuts audio at pauses as it arrives and decodes each chunk once its cut is
/// certain, so a recording has only its last chunk left when it stops.
pub(super) struct ChunkedDecode<'a> {
    tm: &'a TranscriptionManager,
    /// Every chunk's run stops with one cancel.
    mark: CancelMark,
    setup: ChunkSetup,
    model_id: String,
    chunker: Chunker,
    transcripts: Vec<Transcript>,
    /// The first run that failed or was cancelled; nothing more is decoded
    /// after it.
    failure: Option<EngineError>,
    preview: Option<Preview>,
}

const RATE: usize = WHISPER_SAMPLE_RATE as usize;
const PREVIEW_STEP: usize = RATE * 4 / 5;

struct Preview {
    next: usize,
    after: Instant,
    options: Option<transcribe_cpp::RunOptions>,
}

impl<'a> ChunkedDecode<'a> {
    pub(super) fn enable_preview(&mut self) {
        self.preview = Some(Preview {
            next: PREVIEW_STEP,
            after: Instant::now(),
            options: None,
        });
    }

    pub(super) fn push_preview(&mut self, pcm: Vec<f32>) {
        // Discard completed chunks. Only the original recording is finalized.
        self.chunker.push(pcm);
        self.preview_recent();
    }

    fn preview_recent(&mut self) {
        let Some(preview) = self.preview.as_mut() else {
            return;
        };
        let count = self.chunker.samples();
        if count < preview.next || Instant::now() < preview.after || !self.tm.router.is_open() {
            return;
        }
        preview.next = count + PREVIEW_STEP;
        let audio = self.chunker.recent(4 * RATE);
        if audio.len() < PREVIEW_STEP || !audio.iter().any(|s| s.abs() > 0.003) {
            return;
        }
        // Leave the final language decision and chunk boundaries untouched.
        let options = preview.options.get_or_insert_with(|| match &self.setup {
            ChunkSetup::Pending(p) => {
                self.tm
                    .setup_for(&p.info, &p.settings, &p.plan, audio)
                    .run_options
            }
            ChunkSetup::Ready(setup) => setup.run_options.clone(),
        });
        let start = Instant::now();
        let result = self
            .tm
            .run_batch(self.mark, audio.to_vec(), options, &self.model_id);
        // Never queue catch-up previews on a slow machine or after key-up.
        let elapsed = start.elapsed();
        preview.after = Instant::now() + elapsed.max(Duration::from_millis(350));
        if result.is_err() {
            self.preview = None;
        }
        if let Ok(t) = result {
            if self.tm.router.is_open() && !t.text.trim().is_empty() {
                let prefix = if count > audio.len() { "… " } else { "" };
                emit_stream_text(
                    &self.tm.app_handle,
                    "",
                    &format!("{prefix}{}", t.text.trim()),
                );
            }
        }
    }

    pub(super) fn new(
        tm: &'a TranscriptionManager,
        mark: CancelMark,
        setup: ChunkSetup,
        model_id: &str,
        backend: VadBackend,
    ) -> Self {
        // The VAD is only loaded if the audio turns out long enough to cut.
        let app_handle = tm.app_handle.clone();
        Self {
            tm,
            mark,
            setup,
            model_id: model_id.to_string(),
            chunker: Chunker::new(Box::new(move || create_detector(backend, &app_handle))),
            transcripts: Vec::new(),
            failure: None,
            preview: None,
        }
    }

    /// A whole clip's chunks, decoded in order, and the setup they ran with.
    pub(super) fn decode_clip(
        tm: &'a TranscriptionManager,
        mark: CancelMark,
        setup: ChunkSetup,
        audio: Vec<f32>,
        model_id: &str,
        backend: VadBackend,
    ) -> Result<(Vec<Transcript>, RunSetup), EngineError> {
        let mut decode = Self::new(tm, mark, setup, model_id, backend);
        decode.push(audio);
        decode.finish()
    }

    /// Samples pushed so far.
    pub(super) fn samples(&self) -> usize {
        self.chunker.samples()
    }

    /// Chunks decoded so far.
    pub(super) fn decoded(&self) -> usize {
        self.transcripts.len()
    }

    /// Whether a failure already ended the decode; [`finish`](Self::finish)
    /// reports it.
    pub(super) fn failed(&self) -> bool {
        self.failure.is_some()
    }

    /// Adds audio, decoding each chunk it makes certain.
    pub(super) fn push(&mut self, pcm: Vec<f32>) {
        if self.failure.is_some() {
            return;
        }
        let chunks = self.chunker.push(pcm);
        self.decode(chunks);
        if self.failure.is_none() {
            self.preview_recent();
        }
    }

    /// Decodes what is left. Every chunk's transcript in order and the setup
    /// they ran with, or the run that failed or was cancelled.
    pub(super) fn finish(mut self) -> Result<(Vec<Transcript>, RunSetup), EngineError> {
        if self.failure.is_none() {
            let chunks = self.chunker.finish();
            self.decode(chunks);
        }
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        if self.transcripts.len() > 1 {
            info!(
                "Decoded {:.1}s of audio in {} chunks",
                self.samples() as f64 / 16_000.0,
                self.transcripts.len()
            );
        }
        // No chunk at all (no audio) still needs a setup to finish with.
        self.setup.resolve(self.tm, &[]);
        let ChunkSetup::Ready(setup) = self.setup else {
            unreachable!("resolved above")
        };
        Ok((self.transcripts, *setup))
    }

    fn decode(&mut self, chunks: Vec<Vec<f32>>) {
        for chunk in chunks {
            if self.failure.is_some() {
                return;
            }
            // The first chunk picks the language for every chunk.
            let run_options = self.setup.resolve(self.tm, &chunk).run_options.clone();
            let audio_secs = chunk.len() as f64 / 16_000.0;
            let started = Instant::now();
            match self
                .tm
                .run_batch(self.mark, chunk, &run_options, &self.model_id)
            {
                Ok(transcript) => {
                    self.transcripts.push(transcript);
                    // Real-time factor: audio seconds decoded per second of
                    // wall clock. Floored so a near-instant decode reports a
                    // large factor instead of infinity.
                    let elapsed_secs = started.elapsed().as_secs_f64().max(1e-6);
                    info!(
                        "Decoded long-form chunk {} ({:.1}s of audio) in {:.2}s ({:.0}x real time)",
                        self.transcripts.len(),
                        audio_secs,
                        elapsed_secs,
                        audio_secs / elapsed_secs
                    );
                }
                Err(e) => {
                    info!("Chunk decoding stopped: {}", e);
                    self.failure = Some(e);
                }
            }
        }
    }
}
