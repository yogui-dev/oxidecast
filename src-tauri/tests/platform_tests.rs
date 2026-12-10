use oxidecast_lib::platform::capture::{CaptureError, CaptureFrame, CaptureHandle, CaptureTarget, start as start_capture};
use oxidecast_lib::platform::power::{PowerError, PowerStatus, get_power_status};
use oxidecast_lib::platform::render::{RenderTargetConfig, WgpuCompositor};

#[test]
fn platform_power_status_is_accessible_from_core() {
    let status: Result<PowerStatus, PowerError> = get_power_status();
    assert!(status.is_ok(), "el core debe poder consultar el estado de energía vía platform");
    let status = status.unwrap();
    if let Some(p) = status.battery_percent {
        assert!(p <= 100);
    }
}

#[test]
fn platform_render_types_are_accessible() {
    let cfg = RenderTargetConfig::default();
    assert_eq!(cfg.width, 1920);
    // Crear el compositor real (requiere GPU).
    let comp = WgpuCompositor::new(cfg).expect("debe crear compositor wgpu");
    let _ = comp;
}

#[test]
fn platform_capture_types_are_accessible() {
    // Verifica que la API de captura WGC está expuesta y compila desde el core.
    let _target = CaptureTarget::PrimaryMonitor;
    let _ = std::mem::size_of::<CaptureFrame>();
    let _ = std::mem::size_of::<CaptureHandle>();
    let _ = CaptureError::TargetNotFound;
    assert!(true);
}

#[test]
#[ignore = "requiere display y ventana visible; ejecutar con --ignored"]
fn platform_capture_primary_monitor_produces_frames() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut handle = start_capture(CaptureTarget::PrimaryMonitor, tx)
        .expect("debe iniciar la captura del monitor primario");

    // Esperar hasta 3 segundos por al menos un frame.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    let mut got_frame = false;
    while std::time::Instant::now() < deadline {
        if let Ok(frame) = rx.try_recv() {
            assert!(frame.width > 0 && frame.height > 0);
            got_frame = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    handle.stop();
    handle.join();
    assert!(got_frame, "debe haber llegado al menos un frame del monitor primario");
}
