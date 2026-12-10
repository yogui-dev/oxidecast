//! Renderizado con `wgpu` (DX12 en Windows).
//!
//! Fase 1.2: crea el dispositivo, la cola y un render target RGBA 1920×1080.
//! La composición de capas y el interop zero-copy con la textura D3D11 del
//! capturador (WGC) se añadirán en tareas siguientes.

/// Configuración de un render target.
#[derive(Debug, Clone, Copy)]
pub struct RenderTargetConfig {
    pub width: u32,
    pub height: u32,
    pub format: wgpu::TextureFormat,
}

impl Default for RenderTargetConfig {
    fn default() -> Self {
        Self {
            width: 1920,
            height: 1080,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
        }
    }
}

/// Estado del compositor wgpu.
pub struct WgpuCompositor {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub target: wgpu::Texture,
    pub target_view: wgpu::TextureView,
    pub config: RenderTargetConfig,
}

impl WgpuCompositor {
    /// Crea un compositor con el adaptador por defecto (DX12 en Windows).
    pub fn new(config: RenderTargetConfig) -> Result<Self, String> {
        let rt = tokio::runtime::Runtime::new()
            .map_err(|e| format!("no se pudo crear runtime tokio: {e}"))?;
        rt.block_on(async {
            let instance = wgpu::Instance::default();

            let adapter = instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    compatible_surface: None,
                    force_fallback_adapter: false,
                    apply_limit_buckets: false,
                })
                .await
                .map_err(|e| format!("no se encontró adaptador GPU: {e}"))?;

            let (device, queue) = adapter
                .request_device(&wgpu::DeviceDescriptor {
                    label: Some("oxidecast-compositor"),
                    ..Default::default()
                })
                .await
                .map_err(|e| format!("no se pudo crear el dispositivo wgpu: {e}"))?;

            let target = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("render-target"),
                size: wgpu::Extent3d {
                    width: config.width,
                    height: config.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: config.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });

            let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());

            Ok(Self {
                device,
                queue,
                target,
                target_view,
                config,
            })
        })
    }

    /// Limpia el render target con un color (prueba de que el pipeline funciona).
    pub fn clear(&self, color: wgpu::Color) {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("clear-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.target_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(color),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                ..Default::default()
            });
        }
        self.queue.submit(std::iter::once(encoder.finish()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compositor_creates_device_and_target() {
        let comp = WgpuCompositor::new(RenderTargetConfig::default())
            .expect("debe crear el compositor wgpu");
        assert_eq!(comp.config.width, 1920);
        assert_eq!(comp.config.height, 1080);
        // Un clear no debe paniquear.
        comp.clear(wgpu::Color::BLACK);
    }
}
