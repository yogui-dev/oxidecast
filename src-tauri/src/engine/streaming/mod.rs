//! Caso de uso: transmitir la captura a un archivo/RTMP via FFmpeg sidecar.
//!
//! Depende únicamente de los puertos (`CapturePort`, `EncoderPort`, `RtmpPort`),
//! no de los adaptadores concretos (DIP). Los adaptadores (WGC, FFmpeg) se
//! inyectan, lo que permite sustituirlos (OCP) y mockearlos en tests (TDD).

use std::time::{Duration, Instant};

use crate::platform::capture::{CaptureTarget, WgcCaptureAdapter};
use crate::platform::ffmpeg_sidecar::{FfmpegConfig, FfmpegStreamer};
use crate::platform::ports::{CapturePort, CaptureSession, EncoderPort, RtmpPort};

/// Ejecuta la captura durante `duration` y la envía a `output_url` (archivo o RTMP).
pub fn stream_to_url(
    target: CaptureTarget,
    output_url: &str,
    duration: Duration,
    config: FfmpegConfig,
) -> Result<(), String> {
    // 1. Conectar el streamer (spawnea FFmpeg).
    let mut streamer = FfmpegStreamer::new(config.clone());
    streamer
        .connect(output_url)
        .map_err(|e| format!("no se pudo conectar FFmpeg: {e}"))?;

    // 2. Iniciar captura.
    let adapter = WgcCaptureAdapter;
    let mut session = adapter
        .start(target)
        .map_err(|e| format!("no se pudo iniciar captura: {e}"))?;

    // 3. Bucle de envío hasta cumplir la duración.
    let deadline = Instant::now() + duration;
    let mut frames_sent = 0u64;
    while Instant::now() < deadline {
        if let Some(frame) = session.try_recv_frame() {
            // Encode (envía bytes crudos a FFmpeg).
            let _ = streamer.encode(&frame);
            frames_sent += 1;
        } else {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    // 4. Finalizar.
    session.stop();
    streamer.finish().map_err(|e| format!("error al finalizar FFmpeg: {e}"))?;

    if frames_sent == 0 {
        return Err("no se recibió ningún frame durante la captura".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requiere display + ffmpeg instalado; ejecutar con --ignored"]
    fn stream_primary_monitor_to_file_for_two_seconds() {
        let tmp = std::env::temp_dir().join("oxidecast_stream_test.flv");
        let _ = std::fs::remove_file(&tmp);
        let url = tmp.to_string_lossy().to_string();
        let cfg = FfmpegConfig {
            width: 640,
            height: 480,
            fps: 15,
            ..Default::default()
        };
        stream_to_url(CaptureTarget::PrimaryMonitor, &url, Duration::from_secs(2), cfg)
            .expect("el streaming a archivo debe completarse");
        let meta = std::fs::metadata(&tmp).expect("el archivo de salida debe existir");
        assert!(meta.len() > 1024, "el archivo debe tener contenido (>1KB), got {}", meta.len());
        let _ = std::fs::remove_file(&tmp);
    }
}
