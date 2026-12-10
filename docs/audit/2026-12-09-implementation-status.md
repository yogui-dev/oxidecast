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
