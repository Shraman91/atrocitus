use rodio::buffer::SamplesBuffer;
use rodio::mixer::Mixer;
use rodio::{DeviceSinkBuilder, MixerDeviceSink, nz};
use std::f32::consts::TAU;
use std::num::NonZeroU32;
use std::sync::{Mutex, OnceLock};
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
}

impl SoundCue {
    const ALL: [Self; 17] = [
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
    ];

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

/// The caller owns the device for the lifetime of the game. Missing devices are silent.
pub fn initialize() -> Option<MixerDeviceSink> {
    initialize_with_mute(std::env::var_os("ATROCITUS_MUTE").is_some())
}

/// Initializes audio output unless explicitly muted via CLI or `ATROCITUS_MUTE`.
pub fn initialize_with_mute(muted: bool) -> Option<MixerDeviceSink> {
    if muted || std::env::var_os("ATROCITUS_MUTE").is_some() {
        return None;
    }
    let mut device = DeviceSinkBuilder::from_default_device()
        .ok()?
        .with_error_callback(|_| {})
        .open_sink_or_fallback()
        .ok()?;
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

pub fn set_sink(sink: fn(SoundCue)) -> Result<(), fn(SoundCue)> {
    SINK.set(sink)
}
pub fn play(cue: SoundCue) {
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
    audio.mixer.add(audio.clips[index].clone());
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
}
