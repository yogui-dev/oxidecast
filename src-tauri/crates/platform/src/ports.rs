//! Puertos (interfaces) de la aplicación.
//!
//! Definen los contratos que los adaptadores (WGC, wgpu, FFmpeg sidecar, RTMP)
//! implementan. Los casos de uso dependen de estos traits, no de los adaptadores
//! concretos (DIP). Esto permite sustituir NVENC nativo por FFmpeg o mockear
//! en tests (TDD).

use crate::capture::{CaptureFrame, CaptureTarget};
use crate::render::WgpuCompositor;

/// Sesión de captura en curso.
pub trait CaptureSession: Send {
    fn try_recv_frame(&mut self) -> Option<CaptureFrame>;
    fn stop(&mut self);
}

/// Puerto de captura de pantalla/ventana.
pub trait CapturePort: Send + Sync {
    type Session: CaptureSession;
    type Error: std::error::Error + Send + Sync + 'static;

    fn start(&self, target: CaptureTarget) -> Result<Self::Session, Self::Error>;
}

/// Puerto de composición/render.
pub trait RenderPort: Send {
    type Error: std::error::Error + Send + Sync + 'static;

    fn render(&mut self, frame: &CaptureFrame) -> Result<(), Self::Error>;
}

/// Puerto de codificación de video (H.264/HEVC).
pub trait EncoderPort: Send {
    type Error: std::error::Error + Send + Sync + 'static;

    fn encode(&mut self, frame: &CaptureFrame) -> Result<Vec<u8>, Self::Error>;
    fn finish(&mut self) -> Result<(), Self::Error>;
}

/// Puerto de publicación RTMP.
pub trait RtmpPort: Send {
    type Error: std::error::Error + Send + Sync + 'static;

    fn connect(&mut self, url: &str) -> Result<(), Self::Error>;
    fn push(&mut self, data: &[u8]) -> Result<(), Self::Error>;
    fn disconnect(&mut self);
}

// Implementación de RenderPort para el compositor wgpu real.
impl RenderPort for WgpuCompositor {
    type Error = std::io::Error;

    fn render(&mut self, _frame: &CaptureFrame) -> Result<(), Self::Error> {
        // TODO: interop zero-copy con la textura D3D11 del capturador.
        // Por ahora, limpiamos el target para validar el pipeline.
        self.clear(wgpu::Color::BLACK);
        Ok(())
    }
}
