//! Deterministic crossing simulation, 3D diorama and stereo sound.
#[cfg(target_os = "android")]
mod android;
pub mod art;
pub mod course;
pub mod game;
pub mod input;
#[cfg(target_os = "android")]
mod playback;
pub mod sound;
