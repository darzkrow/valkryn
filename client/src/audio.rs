//! Audio System / Sistema de Audio
//! ==================================
//! Audio channels (Music, SFX, Voice), OGG/WAV/MP3 format support,
//! zone music crossfades, 3D spatial panning, and persisted volume controls.
//! See Requirements: 11.1â€“11.5

use bevy::prelude::*;
use valkryn_shared::errors::NetworkError;
use valkryn_shared::serialization::{from_json, to_json};
use valkryn_shared::types::Position3D;
use serde::{Deserialize, Serialize};

/// Supported audio file formats / Formatos de audio soportados (Requirement 11.5)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioFormat {
    Ogg,
    Wav,
    Mp3,
}

impl AudioFormat {
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.trim_start_matches('.').to_ascii_lowercase().as_str() {
            "ogg" => Some(AudioFormat::Ogg),
            "wav" => Some(AudioFormat::Wav),
            "mp3" => Some(AudioFormat::Mp3),
            _ => None,
        }
    }
}

/// Logical audio mixer channels / Canales de mezcla de audio
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AudioChannel {
    Music,
    Sfx,
    Voice,
}

/// Sound effect categories (Requirement 11.2)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SoundEffectCategory {
    Combat,
    Ui,
    Ambient,
}

/// Separate volume controls for Music, SFX, and Voice (Requirement 11.4)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioVolumes {
    pub music: f32,
    pub sfx: f32,
    pub voice: f32,
}

impl Default for AudioVolumes {
    fn default() -> Self {
        Self {
            music: 0.8,
            sfx: 0.9,
            voice: 1.0,
        }
    }
}

impl AudioVolumes {
    pub fn clamped(music: f32, sfx: f32, voice: f32) -> Self {
        Self {
            music: music.clamp(0.0, 1.0),
            sfx: sfx.clamp(0.0, 1.0),
            voice: voice.clamp(0.0, 1.0),
        }
    }

    pub fn to_json(&self) -> Result<String, NetworkError> {
        to_json(self)
    }

    pub fn from_json(data: &str) -> Result<Self, NetworkError> {
        let parsed: Self = from_json(data)?;
        Ok(Self::clamped(parsed.music, parsed.sfx, parsed.voice))
    }
}

/// 3D spatial stereo panning & distance attenuation (Requirement 11.3)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialAudioParams {
    pub left_gain: f32,
    pub right_gain: f32,
    pub attenuation: f32,
}

/// Compute stereo gains and distance attenuation from listener & source 3D positions.
pub fn calculate_spatial_audio(
    listener: Position3D,
    source: Position3D,
    max_distance: f32,
) -> SpatialAudioParams {
    let dist = listener.distance_to(&source);
    let max_d = max_distance.max(0.001);
    let attenuation = (1.0 - (dist / max_d)).clamp(0.0, 1.0);

    let dx = (source.x - listener.x) as f32;
    let pan = (dx / max_d).clamp(-1.0, 1.0); // -1 = full left, +1 = full right
    let angle = (pan + 1.0) * std::f32::consts::FRAC_PI_4; // [0, PI/2]
    let left_gain = angle.cos() * attenuation;
    let right_gain = angle.sin() * attenuation;

    SpatialAudioParams {
        left_gain,
        right_gain,
        attenuation,
    }
}

/// Crossfade state when transitioning background music between zones (Requirement 11.1)
#[derive(Debug, Clone, PartialEq)]
pub struct MusicCrossfade {
    pub from_track: Option<String>,
    pub to_track: String,
    pub duration_secs: f32,
    pub elapsed_secs: f32,
}

impl MusicCrossfade {
    pub fn weights(&self) -> (f32, f32) {
        if self.duration_secs <= 0.0 {
            return (0.0, 1.0);
        }
        let t = (self.elapsed_secs / self.duration_secs).clamp(0.0, 1.0);
        (1.0 - t, t)
    }

    pub fn tick(&mut self, dt_secs: f32) -> bool {
        self.elapsed_secs += dt_secs.max(0.0);
        self.elapsed_secs >= self.duration_secs
    }
}

/// Bevy resource managing music crossfades, spatial SFX, and volumes (powered by rodio when hardware is present).
#[derive(Debug, Clone, Resource, Default)]
pub struct AudioEngine {
    pub current_music: Option<String>,
    pub active_crossfade: Option<MusicCrossfade>,
    pub volumes: AudioVolumes,
    pub played_sfx: Vec<(SoundEffectCategory, String, SpatialAudioParams)>,
}

impl AudioEngine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Check whether a local `rodio` audio output device is available.
    pub fn rodio_device_available() -> bool {
        rodio::OutputStream::try_default().is_ok()
    }

    /// Transition background music to `track` over `fade_secs`.
    pub fn play_music(&mut self, track: impl Into<String>, fade_secs: f32) {
        let next = track.into();
        if self.current_music.as_deref() == Some(next.as_str()) {
            return;
        }
        let prev = self.current_music.replace(next.clone());
        self.active_crossfade = Some(MusicCrossfade {
            from_track: prev,
            to_track: next,
            duration_secs: fade_secs.max(0.0),
            elapsed_secs: 0.0,
        });
    }

    /// Queue a spatial sound effect positioned in 3D space relative to `listener`.
    pub fn play_spatial_sfx(
        &mut self,
        category: SoundEffectCategory,
        asset_path: impl Into<String>,
        listener: Position3D,
        source: Position3D,
        max_distance: f32,
    ) -> SpatialAudioParams {
        let params = calculate_spatial_audio(listener, source, max_distance);
        self.played_sfx.push((category, asset_path.into(), params));
        params
    }
}

/// Bevy system advancing music crossfades every frame.
pub fn update_audio_crossfades(time: Res<Time>, mut engine: ResMut<AudioEngine>) {
    let dt = time.delta_seconds();
    if let Some(xfade) = &mut engine.active_crossfade {
        if xfade.tick(dt) {
            engine.active_crossfade = None;
        }
    }
}

/// Bevy plugin registering `AudioEngine` and crossfade update system.
pub struct AudioSystemPlugin;

impl Plugin for AudioSystemPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AudioEngine>()
            .add_systems(Update, update_audio_crossfades);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_audio_formats_volumes_crossfade_and_spatial_panning() {
        assert_eq!(AudioFormat::from_extension("ogg"), Some(AudioFormat::Ogg));
        assert_eq!(AudioFormat::from_extension(".WAV"), Some(AudioFormat::Wav));
        assert_eq!(AudioFormat::from_extension("mp3"), Some(AudioFormat::Mp3));
        assert_eq!(AudioFormat::from_extension("flac"), None);

        let vols = AudioVolumes::clamped(0.5, 1.4, -0.2);
        assert_eq!(vols.sfx, 1.0);
        assert_eq!(vols.voice, 0.0);
        let json = vols.to_json().unwrap();
        assert_eq!(AudioVolumes::from_json(&json).unwrap(), vols);

        // Source to the right of listener produces higher right_gain than left_gain
        let right = calculate_spatial_audio(
            Position3D::new(0, 0, 0.0),
            Position3D::new(10, 0, 0.0),
            20.0,
        );
        assert!(right.right_gain > right.left_gain);
        assert!((right.attenuation - 0.5).abs() < 0.001);

        let mut engine = AudioEngine::new();
        engine.play_music("town.ogg", 2.0);
        engine.play_music("dungeon.ogg", 2.0);
        let xf = engine.active_crossfade.as_mut().unwrap();
        xf.tick(1.0);
        let (w_from, w_to) = xf.weights();
        assert!((w_from - 0.5).abs() < 0.001);
        assert!((w_to - 0.5).abs() < 0.001);
    }
}
