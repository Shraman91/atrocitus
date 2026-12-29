use rodio::buffer::SamplesBuffer;
use rodio::mixer::Mixer;
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Source, nz};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;
use std::num::NonZeroU32;
use std::sync::{
    Mutex, OnceLock, RwLock,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

// Start, duration, start/end pitch, noise mix, and gain.
type SoundLayer = (f32, f32, f32, f32, f32, f32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundCue {
    WeaponSwing,
    SpellCast,
    Flintlock,
    Dodge,
    ShieldBlock,
    PlayerHurt,
    EnemyHit,
    BonfireRest,
    Loot,
    GreatwoodAwakens,
    GreatwoodWindsUp,
    RootImpact,
    PodBurst,
    GreatwoodStomp,
    GreatwoodSweep,
    SacRupture,
    GreatwoodFalls,
    Footstep,
    MenuClick,
    Deflect,
    GuardBreak,
    BlightWhisper,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioCategory {
    Sfx,
    Ambience,
    Ui,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    pub master: f32,
    pub sfx: f32,
    pub ambience: f32,
    pub ui: f32,
    pub muted: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self::FULL_VOLUME
    }
}

impl AudioSettings {
    const FULL_VOLUME: Self = Self {
        master: 1.0,
        sfx: 1.0,
        ambience: 1.0,
        ui: 1.0,
        muted: false,
    };

    pub fn normalized(self) -> Self {
        let clamp = |value| crate::game::settings::unit_interval(value, 1.0);
        Self {
            master: clamp(self.master),
            sfx: clamp(self.sfx),
            ambience: clamp(self.ambience),
            ui: clamp(self.ui),
            muted: self.muted,
        }
    }

    pub fn gain(self, category: AudioCategory) -> f32 {
        let settings = self.normalized();
        if settings.muted {
            return 0.0;
        }
        settings.master
            * match category {
                AudioCategory::Sfx => settings.sfx,
                AudioCategory::Ambience => settings.ambience,
                AudioCategory::Ui => settings.ui,
            }
    }
}

impl SoundCue {
    const ALL: [Self; 22] = [
        Self::WeaponSwing,
        Self::SpellCast,
        Self::Flintlock,
        Self::Dodge,
        Self::ShieldBlock,
        Self::PlayerHurt,
        Self::EnemyHit,
        Self::BonfireRest,
        Self::Loot,
        Self::GreatwoodAwakens,
        Self::GreatwoodWindsUp,
        Self::RootImpact,
        Self::PodBurst,
        Self::GreatwoodStomp,
        Self::GreatwoodSweep,
        Self::SacRupture,
        Self::GreatwoodFalls,
        Self::Footstep,
        Self::MenuClick,
        Self::Deflect,
        Self::GuardBreak,
        Self::BlightWhisper,
    ];

    pub fn category(self) -> AudioCategory {
        match self {
            Self::MenuClick | Self::Loot | Self::BonfireRest => AudioCategory::Ui,
            Self::GreatwoodAwakens
            | Self::GreatwoodWindsUp
            | Self::GreatwoodFalls
            | Self::BlightWhisper => AudioCategory::Ambience,
            _ => AudioCategory::Sfx,
        }
    }

    fn render(self) -> SamplesBuffer {
        let notes: &[SoundLayer] = match self {
            Self::WeaponSwing => &[(0., 0.12, 500., 130., 0.87, 0.16)],
            Self::SpellCast => &[
                (0., 0.19, 285., 580., 0.16, 0.13),
                (0.04, 0.2, 440., 870., 0., 0.07),
            ],
            Self::Flintlock => &[
                (0., 0.14, 165., 53., 0.52, 0.28),
                (0., 0.047, 300., 110., 0.94, 0.17),
            ],
            Self::Dodge => &[(0., 0.19, 190., 65., 0.84, 0.16)],
            Self::ShieldBlock => &[
                (0., 0.27, 870., 775., 0.19, 0.2),
                (0., 0.06, 230., 100., 0.77, 0.24),
            ],
            Self::PlayerHurt => &[(0., 0.20, 143., 75., 0.24, 0.20)],
            Self::EnemyHit => &[(0., 0.12, 270., 114., 0.45, 0.16)],
            Self::BonfireRest => &[
                (0., 0.63, 196., 196., 0.03, 0.14),
                (0.15, 0.58, 294., 294., 0.02, 0.11),
                (0.30, 0.6, 392., 392., 0.02, 0.09),
            ],
            Self::Loot => &[
                (0., 0.23, 588., 588., 0., 0.11),
                (0.075, 0.28, 784., 784., 0., 0.11),
            ],
            Self::GreatwoodAwakens => &[
                (0., 0.73, 58., 99., 0.25, 0.27),
                (0.12, 0.49, 135., 60., 0.56, 0.19),
            ],
            Self::GreatwoodWindsUp => &[(0., 0.44, 85., 181., 0.38, 0.17)],
            Self::RootImpact => &[
                (0., 0.29, 98., 37., 0.35, 0.26),
                (0.025, 0.19, 163., 45., 0.76, 0.16),
            ],
            Self::PodBurst => &[(0., 0.24, 335., 80., 0.73, 0.25)],
            Self::GreatwoodStomp => &[
                (0., 0.42, 76., 28., 0.22, 0.30),
                (0.015, 0.26, 130., 40., 0.68, 0.17),
            ],
            Self::GreatwoodSweep => &[
                (0., 0.30, 290., 95., 0.88, 0.23),
                (0.05, 0.22, 120., 52., 0.40, 0.18),
            ],
            Self::SacRupture => &[
                (0., 0.21, 458., 91., 0.46, 0.23),
                (0.05, 0.22, 96., 40., 0.23, 0.17),
            ],
            Self::GreatwoodFalls => &[
                (0., 0.54, 91., 34., 0.36, 0.27),
                (0.25, 0.84, 147., 147., 0., 0.12),
                (0.44, 0.88, 220., 220., 0., 0.11),
                (0.61, 0.91, 294., 294., 0., 0.10),
            ],
            Self::Footstep => &[(0.0, 0.09, 172.0, 48.0, 0.65, 0.16)],
            Self::MenuClick => &[(0.0, 0.055, 490.0, 280.0, 0.18, 0.10)],
            Self::Deflect => &[(0.0, 0.19, 1_280.0, 610.0, 0.18, 0.17)],
            Self::GuardBreak => &[(0.0, 0.22, 260.0, 52.0, 0.70, 0.22)],
            Self::BlightWhisper => &[(0.0, 0.72, 118.0, 80.0, 0.84, 0.19)],
        };
        const RATE: NonZeroU32 = nz!(24_000);
        let rate = RATE.get() as f32;
        let samples = |seconds: f32| (seconds * rate).round() as usize;
        let length = notes
            .iter()
            .map(|&(start, duration, ..)| samples(start) + samples(duration))
            .max()
            .unwrap();
        let mut output = vec![0.0; length];
        let mut noise_state = 761_u32;
        for &(start, duration, from, to, noise_mix, gain) in notes {
            let offset = samples(start);
            let mut filtered_noise = 0.;
            for (i, sample) in output[offset..offset + samples(duration)]
                .iter_mut()
                .enumerate()
            {
                let t = i as f32 / rate;
                let life = t / duration;
                let envelope = (t / 0.008).min(1.) * (1. - life).powi(2);
                let phase = TAU * t * (from + (to - from) * life * 0.5);
                noise_state = noise_state
                    .wrapping_mul(1_664_525)
                    .wrapping_add(1_013_904_223);
                let noise = (noise_state >> 8) as f32 / 8_388_608. - 1.;
                filtered_noise += 0.31 * (noise - filtered_noise);
                let tone = phase.sin() * 0.78 + (phase * 2.72).sin() * 0.22;
                *sample += envelope * gain * (tone * (1. - noise_mix) + filtered_noise * noise_mix);
            }
        }
        SamplesBuffer::new(nz!(1), RATE, output)
    }
}

struct Audio {
    mixer: Mixer,
    clips: [SamplesBuffer; SoundCue::ALL.len()],
    last_played: Mutex<[Option<Instant>; SoundCue::ALL.len()]>,
}

static AUDIO: OnceLock<Audio> = OnceLock::new();
static SINK: OnceLock<fn(SoundCue)> = OnceLock::new();
static SETTINGS: RwLock<AudioSettings> = RwLock::new(AudioSettings::FULL_VOLUME);
static FORCED_MUTE: AtomicBool = AtomicBool::new(false);

pub fn set_settings(settings: AudioSettings) {
    if let Ok(mut current) = SETTINGS.write() {
        *current = settings.normalized();
    }
}

/// The caller owns the device for the lifetime of the game. Missing devices are silent.
pub fn initialize() -> Option<MixerDeviceSink> {
    initialize_with_mute(std::env::var_os("ATROCITUS_MUTE").is_some())
}

/// Initializes audio output unless explicitly muted via CLI or `ATROCITUS_MUTE`.
pub fn initialize_with_mute(muted: bool) -> Option<MixerDeviceSink> {
    let muted = muted || std::env::var_os("ATROCITUS_MUTE").is_some();
    FORCED_MUTE.store(muted, Ordering::Relaxed);
    let mut device = open_if_enabled(muted, || {
        DeviceSinkBuilder::from_default_device()
            .ok()?
            .with_error_callback(|_| {})
            .open_sink_or_fallback()
            .ok()
    })?;
    device.log_on_drop(false);
    AUDIO
        .set(Audio {
            mixer: device.mixer().clone(),
            clips: SoundCue::ALL.map(SoundCue::render),
            last_played: Mutex::new([None; SoundCue::ALL.len()]),
        })
        .ok()?;
    Some(device)
}

fn open_if_enabled(
    muted: bool,
    open: impl FnOnce() -> Option<MixerDeviceSink>,
) -> Option<MixerDeviceSink> {
    if muted { None } else { open() }
}

pub fn set_sink(sink: fn(SoundCue)) -> Result<(), fn(SoundCue)> {
    SINK.set(sink)
}
pub fn play(cue: SoundCue) {
    if FORCED_MUTE.load(Ordering::Relaxed) {
        return;
    }
    let gain = SETTINGS
        .read()
        .map_or(0.0, |settings| settings.gain(cue.category()));
    if gain <= 0.0 {
        return;
    }
    if let Some(sink) = SINK.get() {
        sink(cue);
        return;
    }
    let Some(audio) = AUDIO.get() else { return };
    let index = cue as usize;
    let now = Instant::now();
    let Ok(mut last) = audio.last_played.lock() else {
        return;
    };
    // Swarms can land several hits in one update. Avoid layering identical loud transients.
    if last[index].is_some_and(|then| now.duration_since(then) < Duration::from_millis(85)) {
        return;
    }
    last[index] = Some(now);
    drop(last);
    audio.mixer.add(audio.clips[index].clone().amplify(gain));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_cue_has_a_short_audible_signal_with_headroom() {
        for (index, cue) in SoundCue::ALL.into_iter().enumerate() {
            assert_eq!(cue as usize, index);
            let samples: Vec<_> = cue.render().collect();
            let peak = samples.iter().copied().map(f32::abs).fold(0., f32::max);
            assert!((0.04..0.5).contains(&peak), "{cue:?}: peak {peak}");
            assert!((1_000..48_000).contains(&samples.len()), "{cue:?}");
            assert_eq!(samples[0], 0.);
            assert!(samples.last().unwrap().abs() < 0.001);
        }
    }

    #[test]
    fn category_volume_is_clamped_and_respects_mute() {
        let mut settings = AudioSettings {
            master: 0.5,
            sfx: 6.0,
            ambience: -0.2,
            ui: 0.4,
            muted: false,
        };
        assert_eq!(settings.gain(SoundCue::WeaponSwing.category()), 0.5);
        assert_eq!(settings.gain(SoundCue::BlightWhisper.category()), 0.0);
        assert_eq!(settings.gain(SoundCue::BonfireRest.category()), 0.2);
        settings.muted = true;
        assert_eq!(settings.gain(SoundCue::WeaponSwing.category()), 0.0);
    }

    #[test]
    fn a_muted_or_missing_device_keeps_startup_silent() {
        assert!(open_if_enabled(true, || panic!("muted startup tried to open audio")).is_none());
        assert!(open_if_enabled(false, || None).is_none());
    }
}
