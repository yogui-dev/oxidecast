# Auditoría de implementación — OxideCast (2026-12-09)

> Fase 0 del plan `docs/superpowers/plans/2026-12-09-oxidecast-to-midulive-level.md`. Objetivo: saber exactamente qué es real y qué es scaffolding antes de construir encima.

## Leyenda

- **scaffold** — solo tipos/structs/enums o matemáticas puras, sin integración con el SO ni pipeline.
- **partial** — hay lógica real pero incompleta o no cableada al resto.
- **done** — implementado, integrado y con tests que lo verifican end-to-end.

## Módulos del core (`src-tauri/src/engine`)

| Módulo | Archivo(s) | Estado | Evidencia / notas |
|---|---|---|---|
| `capture` | `capture/mod.rs`, `capture/wgc.rs` | **scaffold** | `CaptureManager` guarda targets en un `Vec` en memoria; `create_session` busca por título. No usa `windows-capture` ni `windows` crate. `CaptureFrame.data: Vec<u8>` implica copia CPU (rompe zero-copy). |
| `render` | `render/mod.rs`, `render/pipeline.rs`, `shaders/composite.wgsl` | **scaffold** | Solo structs matemáticos (dimensiones, NDC, config, presets). No crea dispositivo wgpu ni render targets. El shader WGSL existe pero no se compila/ejecuta. |
| `encoder` | `encoder/mod.rs`, `encoder/nvenc.rs` | **scaffold** | Solo enums/structs de configuración (`NvencConfig`, `NvencDualSession`). No inicializa NVENC ni codifica. |
| `network` | `network/mod.rs`, `network/rtmp.rs` | **scaffold** | `RtmpDispatcher` incrementa contadores en `broadcast_packet`; no abre sockets. Backoff matemático implementado y testeado. |
| `audio` | `audio/mod.rs`, `audio/gate.rs`, `audio/limiter.rs` | **partial** | DSP puro (NoiseGate, PeakLimiter) real y testeado. Sin integración con `cpal`/WASAPI ni captura real. |
| `chat` | `chat/mod.rs`, `chat/models.rs` | **scaffold** | Modelo `ChatMessage` + normalización. Sin conectores (Twitch IRC, YouTube polling, Kick Pusher, TikTok). |
| `platform` | `crates/platform` (nuevo) | **partial** | Primer módulo `power` (GetSystemPowerStatus) implementado con tests. Resto por añadir por fase. |
| Pipeline integrado | (no existe) | **scaffold** | No hay hilo que mueva frames captura→render→encode→rtmp. |
| Grabación | (no existe) | **scaffold** | Sin muxer MP4/FLV ni finalización periódica. |
| Importador OBS | `obs_import` (frontend tests) | **scaffold** | Tests frontend (`obsImporter.test.ts`) pero sin motor Rust real. |
| Telemetría GPU/CPU/termal | (no existe) | **scaffold** | Sin sampler ni diagnóstico. |

## Tests existentes

- Rust: `audio_dsp_tests` (4), `capture_tests` (4), `chat_tests` (3), `network_rtmp_tests` (4), `render_tests` (4), `platform_tests` (2) → todos verdes, pero cubren solo modelos/matematicas y el nuevo `platform::power`.
- Frontend (Vitest): 10 archivos de tests (app, chat, connections, dualCanvas, dualCanvasRender, layoutMath, menuBar, obsImporter, packaging, sceneManager) → cubren UI y matemáticas de layout.

## Brechas críticas para "nivel Midulive"

1. **No transmite de verdad** — falta toda la integración OS (WGC, wgpu real, NVENC real, RTMP real).
2. **No hay resiliencia en runtime** — stall detection, recuperación de encoder, búfer circular, fallback frames no están cableados.
3. **Captura por copia CPU** (`Vec<u8>` RGBA) rompe el objetivo zero-copy.
4. **Sin telemetría ni medición** — no hay baseline de RAM/CPU/GPU/FPS.

## Próximo paso

Fase 0, tarea 0.2 (crate `platform` ya creado con `power`). Siguiente: añadir `platform::capture` (WGC) en Fase 1.1.

---

## Actualización 2026-12-10 — Progreso Fase 1 (transmitir de verdad)

| Módulo | Archivo(s) | Estado | Evidencia |
|---|---|---|---|
| `platform::capture` | `crates/platform/src/capture.rs` | **done (parcial)** | WGC real con `windows-capture 2.0`; textura D3D11 zero-copy + bytes RGBA; test real (frame del monitor primario). |
| `platform::render` | `crates/platform/src/render.rs` | **partial** | wgpu DX12, render target 1920×1080, clear pass; test de dispositivo GPU en verde. Interop zero-copy pendiente. |
| `platform::ffmpeg_sidecar` | `crates/platform/src/ffmpeg_sidecar.rs` | **done (parcial)** | H.264 (libx264/h264_nvenc) + FLV/RTMP vía FFmpeg sidecar; adaptador de `EncoderPort`/`RtmpPort`. |
| `platform::ports` | `crates/platform/src/ports.rs` | **done** | Traits `CapturePort`, `CaptureSession`, `RenderPort`, `EncoderPort`, `RtmpPort` (SOLID/DIP). |
| `engine::streaming` | `src/engine/streaming/mod.rs` | **done (parcial)** | Caso de uso `stream_to_url` orquesta captura→FFmpeg; test end-to-end validado (2 s → archivo FLV > 1 KB). |
| `platform_tests` | `tests/platform_tests.rs` | **done** | 4 tests verdes (power, capture types, render types, render device). |

### Arquitectura
- `#![forbid(unsafe_code)]` en core; todo FFI aislado en `platform`.
- Puertos en `platform::ports`; adaptadores los implementan; caso de uso depende solo de traits.
- NVENC nativo diferido a favor de FFmpeg sidecar (sustituible vía OCP).

### Pendientes (mañana)
1. Interop zero-copy WGC→wgpu (importar ID3D11Texture2D en wgpu).
2. Multistream (≥2 destinos RTMP) + grabación MP4 simultánea.
3. Stall detection + reconexión por destino.
4. Medir CPU/RAM/GPU vs baseline.
5. (Opcional) Extraer puertos a crate `domain` para Clean Architecture completa.
