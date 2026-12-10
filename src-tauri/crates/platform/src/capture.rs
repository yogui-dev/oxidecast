//! Captura de pantalla/ventana vía Windows Graphics Capture (WGC).
//!
//! Envuelve el crate `windows-capture` detrás de una API segura. Entrega la
//! textura D3D11 cruda (`ID3D11Texture2D`) para composición zero-copy; la copia
//! a CPU (`Frame::buffer()`) queda disponible pero desaconsejada en el hot path.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::thread::{self, JoinHandle};

use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows_capture::capture::{Context, GraphicsCaptureApiHandler};
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::monitor::Monitor;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
    GraphicsCaptureItemType, MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
};
use windows_capture::window::Window;

/// Objetivo de captura.
#[derive(Debug, Clone)]
pub enum CaptureTarget {
    /// Ventana cuyo título contiene la cadena dada.
    Window(String),
    /// Monitor principal.
    PrimaryMonitor,
    /// Monitor por índice.
    Monitor(usize),
}

/// Cuadro capturado: textura D3D11 (zero-copy) + bytes RGBA (para codificación).
#[derive(Clone)]
pub struct CaptureFrame {
    pub texture: ID3D11Texture2D,
    pub width: u32,
    pub height: u32,
    /// Bytes RGBA sin padding (CPU readback). Poblado por el capturador.
    pub rgba: Vec<u8>,
}

/// Errores de captura.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureError {
    TargetNotFound,
    InvalidTarget,
    StartFailed(String),
}

impl std::fmt::Display for CaptureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TargetNotFound => write!(f, "objetivo de captura no encontrado"),
            Self::InvalidTarget => write!(f, "objetivo de captura inválido"),
            Self::StartFailed(msg) => write!(f, "no se pudo iniciar la captura: {msg}"),
        }
    }
}

impl std::error::Error for CaptureError {}

/// Handle de una sesión de captura en curso. Llamar a `stop()` para terminar.
pub struct CaptureHandle {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl CaptureHandle {
    /// Señala a la sesión que debe detenerse (se efectúa en el siguiente frame).
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// Espera a que el hilo de captura termine.
    pub fn join(&mut self) {
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }

    /// Indica si se ha solicitado la parada.
    pub fn is_stop_requested(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

impl Drop for CaptureHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

// Handler interno para windows-capture.
struct Handler {
    tx: Sender<CaptureFrame>,
    stop: Arc<AtomicBool>,
}

impl GraphicsCaptureApiHandler for Handler {
    type Flags = (Sender<CaptureFrame>, Arc<AtomicBool>);
    type Error = Box<dyn std::error::Error + Send + Sync>;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        let (tx, stop) = ctx.flags;
        Ok(Self { tx, stop })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        if self.stop.load(Ordering::Relaxed) {
            control.stop();
            return Ok(());
        }

        let texture = frame.as_raw_texture().clone();
        let width = frame.width();
        let height = frame.height();

        // Readback a CPU (RGBA) para codificación/pipeline.
        let rgba = match frame.buffer() {
            Ok(buf) => {
                let mut tmp = Vec::new();
                buf.as_nopadding_buffer(&mut tmp).to_vec()
            }
            Err(_) => Vec::new(),
        };

        let cf = CaptureFrame {
            texture,
            width,
            height,
            rgba,
        };
        // Si el receptor se fue, ignoramos el error (sesión terminando).
        let _ = self.tx.send(cf);
        Ok(())
    }

    fn on_closed(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

/// Adaptador de captura WGC que implementa `CapturePort`.
#[derive(Default, Clone, Copy)]
pub struct WgcCaptureAdapter;

/// Sesión de captura WGC (implementa `CaptureSession`).
pub struct WgcCaptureSession {
    handle: CaptureHandle,
    rx: std::sync::mpsc::Receiver<CaptureFrame>,
}

impl crate::ports::CaptureSession for WgcCaptureSession {
    fn try_recv_frame(&mut self) -> Option<CaptureFrame> {
        self.rx.try_recv().ok()
    }

    fn stop(&mut self) {
        self.handle.stop();
        self.handle.join();
    }
}

impl crate::ports::CapturePort for WgcCaptureAdapter {
    type Session = WgcCaptureSession;
    type Error = CaptureError;

    fn start(&self, target: CaptureTarget) -> Result<Self::Session, Self::Error> {
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = start(target, tx)?;
        Ok(WgcCaptureSession { handle, rx })
    }
}

/// Inicia una sesión de captura. Los frames se envían por `tx`.
pub fn start(
    target: CaptureTarget,
    tx: Sender<CaptureFrame>,
) -> Result<CaptureHandle, CaptureError> {
    let stop = Arc::new(AtomicBool::new(false));
    let stop_clone = stop.clone();
    let flags = (tx, stop_clone);

    // Resolver el item y lanzar el hilo genérico.
    match target {
        CaptureTarget::Window(title) => {
            let item = Window::from_contains_name(&title)
                .map_err(|_| CaptureError::TargetNotFound)?;
            spawn_capture(item, flags, stop.clone())
        }
        CaptureTarget::PrimaryMonitor => {
            let item = Monitor::primary().map_err(|_| CaptureError::TargetNotFound)?;
            spawn_capture(item, flags, stop.clone())
        }
        CaptureTarget::Monitor(idx) => {
            let item = Monitor::from_index(idx).map_err(|_| CaptureError::TargetNotFound)?;
            spawn_capture(item, flags, stop.clone())
        }
    }
}

fn spawn_capture<T>(
    item: T,
    flags: (Sender<CaptureFrame>, Arc<AtomicBool>),
    stop: Arc<AtomicBool>,
) -> Result<CaptureHandle, CaptureError>
where
    T: TryInto<GraphicsCaptureItemType> + Send + 'static,
{
    let settings = Settings::new(
        item,
        CursorCaptureSettings::Default,
        DrawBorderSettings::Default,
        SecondaryWindowSettings::Default,
        MinimumUpdateIntervalSettings::Default,
        DirtyRegionSettings::Default,
        ColorFormat::Rgba8,
        flags,
    );

    let thread = thread::spawn(move || {
        if let Err(e) = Handler::start(settings) {
            eprintln!("WGC capture error: {e}");
        }
    });

    Ok(CaptureHandle {
        stop,
        thread: Some(thread),
    })
}
