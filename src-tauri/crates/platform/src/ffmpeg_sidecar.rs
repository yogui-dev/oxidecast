//! Adaptador FFmpeg sidecar.
//!
//! Convierte frames RGBA crudos en un stream H.264 y lo publica a un destino
//! RTMP (o archivo). Usa el binario `ffmpeg` instalado en el sistema. Permite
//! "transmitir de verdad" sin implementar NVENC/RTMP en Rust; es un adaptador
//! más del puerto `EncoderPort`/`RtmpPort` (OCP: sustituible por NVENC nativo).

use std::io::Write;
use std::process::{Child, ChildStdin, Command, Stdio};

use crate::capture::CaptureFrame;
use crate::ports::{EncoderPort, RtmpPort};

/// Configuración del streamer FFmpeg.
#[derive(Debug, Clone)]
pub struct FfmpegConfig {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub video_codec: String,
}

impl Default for FfmpegConfig {
    fn default() -> Self {
        Self {
            width: 1920,
            height: 1080,
            fps: 30,
            video_codec: "libx264".to_string(),
        }
    }
}

/// Streamer FFmpeg sidecar.
pub struct FfmpegStreamer {
    config: FfmpegConfig,
    url: Option<String>,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
}

impl FfmpegStreamer {
    pub fn new(config: FfmpegConfig) -> Self {
        Self {
            config,
            url: None,
            child: None,
            stdin: None,
        }
    }

    /// Escribe bytes crudos a stdin del proceso FFmpeg.
    pub fn write_raw(&mut self, data: &[u8]) -> std::io::Result<()> {
        if let Some(stdin) = self.stdin.as_mut() {
            stdin.write_all(data)?;
            stdin.flush()?;
        }
        Ok(())
    }
}

impl RtmpPort for FfmpegStreamer {
    type Error = std::io::Error;

    fn connect(&mut self, url: &str) -> Result<(), Self::Error> {
        self.url = Some(url.to_string());
        let cfg = &self.config;
        let size = format!("{}x{}", cfg.width, cfg.height);
        let mut cmd = Command::new("ffmpeg");
        cmd.args([
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &size,
            "-r",
            &cfg.fps.to_string(),
            "-i",
            "pipe:0",
            "-c:v",
            &cfg.video_codec,
            "-preset",
            "veryfast",
            "-pix_fmt",
            "yuv420p",
            "-f",
            "flv",
            url,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

        let mut child = cmd.spawn()?;
        self.stdin = child.stdin.take();
        self.child = Some(child);
        Ok(())
    }

    fn push(&mut self, data: &[u8]) -> Result<(), Self::Error> {
        self.write_raw(data)
    }

    fn disconnect(&mut self) {
        // Cerrar stdin para que FFmpeg finalice.
        self.stdin.take();
        if let Some(mut child) = self.child.take() {
            let _ = child.wait();
        }
    }
}

impl EncoderPort for FfmpegStreamer {
    type Error = std::io::Error;

    fn encode(&mut self, frame: &CaptureFrame) -> Result<Vec<u8>, Self::Error> {
        if !frame.rgba.is_empty() {
            self.write_raw(&frame.rgba)?;
        }
        // La codificación real ocurre dentro de FFmpeg; devolvemos vacío.
        Ok(Vec::new())
    }

    fn finish(&mut self) -> Result<(), Self::Error> {
        self.disconnect();
        Ok(())
    }
}

impl Drop for FfmpegStreamer {
    fn drop(&mut self) {
        self.disconnect();
    }
}
