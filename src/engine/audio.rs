use std::sync::OnceLock;

/// Optional event sink for the host audio backend. The terminal build runs silently by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundCue {
    GreatwoodAwakens,
    RootImpact,
    PodBurst,
    SacRupture,
    GreatwoodFalls,
}

static SINK: OnceLock<fn(SoundCue)> = OnceLock::new();

pub fn set_sink(sink: fn(SoundCue)) -> Result<(), fn(SoundCue)> {
    SINK.set(sink)
}
pub fn play(cue: SoundCue) {
    if let Some(sink) = SINK.get() {
        sink(cue);
    }
}
