//! Crate `platform` de OxideCast: único lugar con código `unsafe` (FFI con las APIs
//! del sistema operativo). El resto del workspace declara `#![forbid(unsafe_code)]`
//! y depende de este crate a través de APIs seguras, siguiendo el patrón de Midulive.
//!
//! Submódulos previstos (se irán añadiendo por fase):
//! - `power`: estado de energía y modo de bajo consumo (Fase 0).
//! - `capture`: WGC / DXGI (Fase 1).
//! - `render`: wgpu / D3D11 interop (Fase 1).
//! - `encode`: NVENC (Fase 1).
//! - `audio`: WASAPI / cpal (Fase 1).
//! - `thermal`: temperatura y throttling (Fase 3).

pub mod capture;
pub mod ffmpeg_sidecar;
pub mod ports;
pub mod power;
pub mod render;

pub use capture::{CaptureError, CaptureFrame, CaptureHandle, CaptureTarget, WgcCaptureAdapter, WgcCaptureSession, start as start_capture};
pub use ffmpeg_sidecar::{FfmpegConfig, FfmpegStreamer};
pub use ports::{CapturePort, CaptureSession, EncoderPort, RenderPort, RtmpPort};
pub use power::{PowerError, PowerStatus, get_power_status};
pub use render::{RenderTargetConfig, WgpuCompositor};
