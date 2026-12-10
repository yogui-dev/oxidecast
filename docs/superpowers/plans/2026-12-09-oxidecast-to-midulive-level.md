# OxideCast → Nivel Midulive: Plan de Mejora por Fases

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Llevar OxideCast Studio (Windows, Rust + Tauri v2) al nivel funcional y de calidad de Midulive (macOS), sin perder su identidad (Windows, NVENC, dual-canvas 16:9 + 9:16, < 80 MB RAM, MIT). El resultado debe ser una app que **transmite de verdad** a múltiples destinos con resiliencia, UX pulida y rendimiento medido y verificado.

**Architecture:** Mantener la arquitectura de dos capas (React/Tailwind UI ↔ Rust core vía Tauri IPC tipado). Introducir una **capa `platform` estilo Midulive** para aislar todo FFI (WGC, D3D11, NVENC, WASAPI, Media Foundation) detrás de APIs seguras y testables, y un **pipeline unificado** captura → compositor (wgpu) → encoder (NVENC) → muxer (FLV) → despachador RTMP (tokio), con un único encode por canvas compartido por todos los destinos. Añadir resiliencia por componente (stall detection, recuperación en hilo auxiliar, reconexión exponencial con búfer circular, fallback frames) y telemetría de GPU/CPU/termal.

**Tech Stack:** Rust 1.80+ (stable-x86_64-pc-windows-msvc), Tauri v2, `wgpu` (DX12), `windows-capture`/`windows` crate (WGC + DXGI), `nvenc` (bindings NVENC o `ffmpeg-next` con feature nvenc), `cpal` (WASAPI), `tokio`, `flv`/`rtmp` (crate `scrap`/`rtmp` o implementación propia), React 18, TypeScript, Tailwind, Vite, Vitest, Criterion (benchmarks), `tracing`.

**Spec de referencia:** `docs/superpowers/specs/2026-11-23-oxidecast-design.md` (visión) + `docs/superpowers/plans/2026-11-23-oxidecast-mvp.md` (MVP). **Análisis de Midulive:** `cerebro-digital/temas/proyectos/2026-12-09-midulive-analisis.md`.

**Non-goals (fuera de alcance):** port a macOS (Midulive es Mac-only; OxideCast es Windows-only y debe seguir siéndolo), soporte de plugins comunitarios (Fase 3 del roadmap original, diferido), streaming a WebRTC/SRT (solo RTMP/RTMPS), edición avanzada de escenas (filtros ya existen).

---

## 0. Diagnóstico honesto del estado actual

Antes de planificar, reconocer qué hay y qué falta. El MVP se marcó como "completo" pero el código del core es **mayormente scaffolding**:

| Módulo | Estado real | Evidencia |
|---|---|---|
| `engine/capture/wgc.rs` | Solo tipos + `CaptureManager` en memoria (sin WGC real). | No usa `windows-capture` ni `windows` crate; `create_session` busca por título en un `Vec`. |
| `engine/render/pipeline.rs` | Solo structs matemáticas (dimensiones, NDC, config). | No crea dispositivo wgpu ni render targets reales. |
| `engine/encoder/nvenc.rs` | Solo enums/structs de configuración. | No inicializa NVENC ni codifica frames. |
| `engine/network/rtmp.rs` | Solo modelo + backoff matemático. | `broadcast_packet` solo incrementa contadores; no abre sockets. |
| `engine/audio/*` | Lógica DSP pura (gate, limiter). | No integra `cpal`/WASAPI ni captura real. |
| `engine/chat/*` | Modelo `ChatMessage` + tests. | Sin conectores (Twitch IRC, YouTube polling, Kick Pusher, TikTok). |
| Pipeline integrado | **No existe.** | No hay hilo que mueva frames captura→render→encode→rtmp. |
| Resiliencia | **No existe.** | Sin stall detection, recuperación de encoder, búfer circular, fallback frames en runtime. |
| Telemetría GPU/CPU/termal | **No existe.** | Sin sampler ni diagnóstico. |
| Grabación | **No existe.** | Sin muxer MP4/FLV ni finalización periódica. |
| Importador OBS | **Parcial.** | `obs_import` no está en el árbol actual (solo frontend tests). |

**Consecuencia:** OxideCast hoy es una UI + modelos + tests unitarios de matemáticas. Para "nivel Midulive" hace falta construir el motor real. Este plan asume ese trabajo.

---

## 1. Brecha funcional vs Midulive (tabla de paridad)

| Capacidad de Midulive | OxideCast actual | Prioridad |
|---|---|---|
| Captura pantalla/ventana/cámara/mic | Tipos WGC (sin implementación) | P1 |
| Composición GPU NV12/RGBA, zero-copy | Structs matemáticos (sin wgpu real) | P1 |
| Encode hardware (H.264/HEVC/AV1) con warm-up | Config structs (sin NVENC real) | P1 |
| Multistream RTMP con reconexión exponencial | Modelo + backoff (sin sockets) | P1 |
| Lienzo vertical 9:16 simultáneo | Structs `DualRenderTarget` | P1 |
| Chat unificado con pop-out | Modelo + UI parcial | P3 |
| Importador OBS | Frontend tests, sin motor | P3 |
| Grabación MP4 crash-safe | No existe | P2 |
| Bitrate adaptativo por destino | No existe | P2 |
| Stall detection + recreación de encoder | No existe | P2 |
| Pre-flight checks (mic mudo, fuente negra, sin key) | No existe | P3 |
| Status bar GPU/termal/power + diagnóstico | No existe | P3 |
| Adaptive preview FPS bajo carga GPU | No existe | P3 |
| Reconexión con búfer circular 3s | No existe | P2 |
| Fallback frame al cerrar/minimizar juego | Tipo `FallbackFrameGenerator` (no conectado) | P2 |
| Thermal/power awareness | No existe | P4 |
| Telemetría y benchmarks | No existe | P0 |

---

## 2. Fases

### Fase 0 — Auditoría honesta y línea base (1 semana)

**Objetivo:** saber exactamente qué funciona y medir antes de optimizar. Sin medición no hay "nivel Midulive".

**Tasks:**

- [ ] **0.1 Inventario de implementación real.** Crear `docs/audit/2026-12-09-implementation-status.md` con una tabla módulo×(tipos / lógica pura / integración OS / tests) y marcar cada item como `scaffold | partial | done`. Fuente: lectura de `src-tauri/src`.
- [ ] **0.2 Añadir crate `platform` aislado.** Crear `src-tauri/crates/platform` (workspace member) que contenga todo FFI: WGC, D3D11, NVENC, WASAPI, Media Foundation, IOKit-equivalente (Windows: `GetSystemPowerStatus`, WMI térmico). El core declara `#![forbid(unsafe_code)]` y depende solo de `platform`. (Patrón Midulive.)
- [ ] **0.3 Harness de medición.** Añadir `criterion` para micro-benchmarks (limitador, normalización NDC, backoff) y un binario `oxidecast-bench` que mida FPS real, memoria RSS y uso de GPU/NVENC durante una captura de 60 s. Guardar resultados en `docs/benchmarks/`.
- [ ] **0.4 CI de rendimiento.** Workflow `.github/workflows/bench.yml` que corra los benchmarks en cada PR y falle si RSS > 80 MB en reposo o FPS < 55 en captura 1080p60.
- [ ] **0.5 Definir presupuestos numéricos.** Documentar en el spec: RAM reposo < 80 MB, RAM streaming 1080p60 < 200 MB, CPU composición < 5% de un núcleo en reposo, GPU < 30% en composición simple, latencia captura→encode < 16 ms, 0 frames perdidos en 30 min a 1080p60 con upload suficiente.

**Definition of Done:** documento de auditoría commiteado; crate `platform` compila; baseline de métricas guardado.

---

### Fase 1 — Pipeline end-to-end de un solo canvas (2–3 semanas)

**Objetivo:** la app **transmite de verdad** a un destino RTMP en 1080p60. Sin esto, nada de lo demás importa.

**Tasks:**

- [ ] **1.1 Captura real con WGC.** Implementar `platform::capture::WgcCapture` usando `windows-capture` crate (o `windows` crate con `GraphicsCaptureItem`). Entrega `ID3D11Texture2D` compartido (no CPU readback). API: `start(target) -> CaptureSession` con callback `on_frame(texture, pts)`. Tests: captura de ventana de prueba por 5 s sin panic; fallback a negro si la ventana se cierra.
- [ ] **1.2 Compositor wgpu real.** Implementar `platform::render::WgpuCompositor`: dispositivo DX12, cola, render target RGBA/NV12 1920×1080, shader WGSL existente. Recibe la textura WGC vía `ID3D11Texture2D` compartido (zero-copy) y compone capas (fuentes, overlays). Tests: render offscreen a PNG y comparación por hash (prueba de no corrupción).
- [ ] **1.3 NVENC real.** Implementar `platform::encode::NvencEncoder` (bindings `nvenc-sys` o `ffmpeg-next` con feature nvenc). H.264 LowLatency, CBR, GOP 2s, warm-up con frame dummy (PTS -1). API: `encode(texture) -> Vec<NalPacket>`. Tests: encode de 10 frames produce ≥1 keyframe; `using_hardware() == Some(true)` en RTX.
- [ ] **1.4 Muxer FLV.** Implementar `platform::mux::FlvMuxer` que empaquete NALs en FLV tags con timestamps. Tests: round-trip de un GOP produce FLV válido (parseable por ffprobe).
- [ ] **1.5 Despachador RTMP real.** Implementar `network::rtmp::RtmpDispatcher` con `tokio`: conexión TCP, handshake RTMP, publicación (`publish`), envío de video/audio, reconexión exponencial (ya modelada). Integrar búfer circular de 3 s. Tests: conexión a servidor RTMP local de prueba (usar `rtmpdump`/`srs` en CI o mock TCP).
- [ ] **1.6 Hilo de pipeline.** Crear `engine::pipeline::Pipeline` que orqueste captura→compositor→encoder→muxer→dispatcher en un hilo dedicado con canales `crossbeam`. Exponer `start() / stop() / stats()`. Integrar con Tauri commands.
- [ ] **1.7 Audio mínimo.** Integrar `cpal` WASAPI loopback para mic + sistema, mezcla a stereo f32 48 kHz, cadena DSP existente, encode AAC (usar `fdk-aac` o `ffmpeg`), inyectar en FLV/RTMP. Tests: señal de +6 dBFS sale limitada a -1.0 dBFS.
- [ ] **1.8 UI de control mínimo.** Botón Start/Stop que invoca `pipeline.start/stop`, indicador de estado (conectado/desconectado), FPS y bitrate en vivo.

**Definition of Done:** stream real de 5 minutos a un servidor RTMP local (o YouTube/Twitch de prueba) en 1080p60 sin crash, con audio, verificado con `ffprobe`/OBS como receptor.

---

### Fase 2 — Dual canvas + multistream + grabación (2 semanas)

**Objetivo:** paridad con la propuesta central de OxideCast (dual canvas) y con Midulive (un encode por canvas, N destinos).

**Tasks:**

- [ ] **2.1 Segundo render target + encoder.** Extender compositor y NVENC a dos sesiones paralelas (16:9 1080p + 9:16 1080×1920). Un único frame compuesto alimenta ambas (escalado/crop en shader). Tests: ambos targets producen NALs válidos simultáneamente.
- [ ] **2.2 Fan-out por canal.** `RtmpDispatcher` enruta paquetes por `AspectRatioChannel` a los endpoints correctos (horizontal → YouTube/Twitch/Kick; vertical → TikTok/Instagram). Tests: paquete vertical no llega a endpoint horizontal.
- [ ] **2.3 Bitrate adaptativo por destino.** Cada endpoint puede pedir reducción de bitrate si su cola supera umbral; el encoder ajusta por destino sin afectar a los demás (Midulive: "a single slow destination drops frames without hurting the others"). Tests: simular destino lento → su bitrate baja, el otro no.
- [ ] **2.4 Grabación MP4 crash-safe.** Muxer MP4 con `moov` periódico (cada 2 min) reusando el mismo encode. Tests: matar el proceso a los 90 s → archivo reproducible hasta ~90 s.
- [ ] **2.5 Migración OBS real.** Implementar `engine::importer::ObsImporter` que lea `%APPDATA%\obs-studio\basic\scenes\*.json` y `basic.ini`, mapee fuentes (game_capture→WGC, dshow→MediaFoundation, browser→WebView2, image/color→textura, wasapi→cpal) y aplique Smart Layout Anchor para generar el canvas vertical. Tests: importar una colección OBS de prueba produce escena válida con ambos lienzos.
- [ ] **2.6 Smart Layout Anchor en runtime.** Al mover una capa en 16:9, recalcular posición proporcional en 9:16 (ya modelado en `layoutMath.ts`); permitir desacoplar. Tests frontend existentes + tests de round-trip.

**Definition of Done:** stream simultáneo a ≥2 destinos (uno horizontal, uno vertical) + grabación local, con importación de una escena OBS real.

---

### Fase 3 — Resiliencia y UX de nivel Midulive (2 semanas)

**Objetivo:** la app sobrevive a fallos reales y avisa al usuario, como Midulive.

**Tasks:**

- [ ] **3.1 Stall detection del encoder.** Si NVENC acepta frames pero no entrega salida en 3 s, recrear la sesión en hilo auxiliar (`oxidecast-nvenc-rebuild`) con cooldown 2 s. Reutilizar patrón de Midulive (`recover`/`install`/`generation`). Tests: simular sesión colgada → se recrea, stream continúa con keyframe.
- [ ] **3.2 Reconexión con búfer circular.** Socket RTMP caído → retener últimos 3 s, reconectar con backoff 1/2/4/8/10 s, reenviar búfer. Tests: cortar socket → reconecta, sin pérdida de frames tras reconexión.
- [ ] **3.3 Fallback frames en runtime.** `GraphicsCaptureItem::Closed` → conmutar a placa "Esperando juego..." en ≤16 ms sin cortar stream. Tests: cerrar ventana capturada → frame de fallback aparece en el stream.
- [ ] **3.4 Desconexión de micrófono.** Evento de dispositivo → silencio temporal + reconexión al micrófono predeterminado. Tests: simular desconexión → no crash, audio se reanuda.
- [ ] **3.5 Pre-flight checks.** Antes de ir live: mic mudo/silencioso, fuente negra, destino sin key → avisos con acción sugerida. Tests: cada condición genera el finding correcto.
- [ ] **3.6 Chat unificado real.** Conectores: Twitch IRC (WebSocket), YouTube (polling `liveChatMessages/list`), Kick (Pusher WS), TikTok (local). Normalizar a `ChatMessage`. UI con pop-out window (`tauri::WebviewWindowBuilder`) y modo ghost overlay (`set_always_on_top`, `set_ignore_cursor_events`). Tests: mensaje Twitch aparece normalizado; pop-out no bloquea el render loop.
- [ ] **3.7 Status bar de salud.** GPU usage (NVAPI o DXGI), NVENC hardware confirmado, termal (WMI/ACPI), low power mode (`GetSystemPowerStatus`), frames lagged. Diagnóstico ordenado por gravedad con acciones de un clic. Tests: `diagnose()` con GPU saturada devuelve finding `Warn`.

**Definition of Done:** stream de 30 min con desconexión de red simulada a los 10 min y cierre de juego a los 20 min → stream se recupera y termina sin crash; chat pop-out funcional.

---

### Fase 4 — UX y pulido (1–2 semanas)

**Objetivo:** experiencia al nivel de Midulive (importación sin fricción, atajos, i18n).

**Tasks:**

- [ ] **4.1 Atajos de teclado.** Start/stop (Shift+Ctrl+S), record (Shift+Ctrl+R), escenas (Ctrl+1..9), settings (Ctrl+,), undo/redo, copy/paste de escena, nudge con flechas, zoom chat. Tests: cada atajo dispara la acción.
- [ ] **4.2 i18n español/inglés.** Extraer strings a archivos de traducción; toggle en settings. Tests: cambio de idioma actualiza UI.
- [ ] **4.3 Escenas y transiciones.** Cut/fade/fade-to-black 150 ms–1.5 s entre escenas. Tests: transición no bloquea el encode.
- [ ] **4.4 Efectos por fuente.** Máscara redonda/circular, borde, sombra, background removal de cámara (sin croma, vía MediaPipe o DirectML/ONNX en GPU). Tests: efecto aplicado no rompe zero-copy.
- [ ] **4.5 Browser source.** WebView2 con fondo transparente, CSS custom, 10–60 fps, solo mientras visible. Tests: fuente browser captura frames.
- [ ] **4.6 Cámara background removal.** Segmentación en GPU (MediaPipe Selfie o modelo ONNX vía DirectML). Tests: salida con fondo transparente.

**Definition of Done:** demo de 5 minutos mostrando todas las capacidades sin crash.

---

### Fase 5 — Hardening de rendimiento y verificación (1 semana)

**Objetivo:** demostrar con números que se alcanza el nivel Midulive en Windows.

**Tasks:**

- [ ] **5.1 Verificación zero-copy real.** Profiler de GPU (PIX/RenderDoc) confirmando que no hay `ReadPixels`/copias CPU en el path captura→encode. Documentar en `docs/perf/zero-copy-verification.md`.
- [ ] **5.2 Medición y ajuste.** Ejecutar el harness de Fase 0 durante 30 min de stream real; ajustar hasta cumplir los presupuestos de §Fase 0.5. Guardar resultados en `docs/benchmarks/2026-...md`.
- [ ] **5.3 Thermal/power awareness.** Detectar low power mode y thermal state; bajar fps de preview o resolución; avisar. Tests: simulación de low power → finding.
- [ ] **5.4 Adaptive preview FPS.** Si GPU > 95%, bajar preview a 30 fps para priorizar encode. Tests: bajo carga, preview baja, encode no.
- [ ] **5.5 Revisión de seguridad.** Auditoría de dependencias (`cargo audit`, `pnpm audit`), validación de stream keys (permisos 600), no loguear keys. Tests: secretos no aparecen en logs.

**Definition of Done:** documento de benchmarks con números reales cumpliendo todos los presupuestos; `cargo audit` y `pnpm audit` sin vulnerabilidades críticas.

---

## 3. Orden de ejecución recomendado y dependencias

```
Fase 0 (auditoría + baseline + crate platform)
  └─► Fase 1 (pipeline real E2E)  ← hito crítico: "transmite de verdad"
        ├─► Fase 2 (dual canvas + multistream + grabación + importador)
        │     └─► Fase 3 (resiliencia + UX chat/status)
        │           └─► Fase 4 (UX pulido)
        └─► Fase 5 (hardening)  ← puede correr en paralelo a partir de Fase 2
```

**Regla:** no pasar a la siguiente fase sin cumplir el Definition of Done de la anterior. Especialmente: no optimizar (Fase 5) sin pipeline real (Fase 1) y medición (Fase 0).

## 4. Riesgos y mitigaciones

| Riesgo | Mitigación |
|---|---|
| NVENC bindings inestables en Rust | Evaluar `ffmpeg-next` con feature `nvenc` como fallback; abstraer tras trait `VideoEncoder` (patrón Midulive `platform::vt`). |
| WGC + wgpu zero-copy requiere D3D11 interop | Usar `wgpu::hal` D3D12 con shared handles; documentar restricciones de Feature Level. |
| AAC encoding sin crate maduro en Rust | Usar `fdk-aac` vía FFI o delegar a FFmpeg CLI como sidecar (menos ideal). |
| Scope creep (Midulive tiene ~38 commits pero mucha UX) | Mantener non-goals; priorizar Fase 1–3 antes que Fase 4. |
| Medición en máquina del usuario (RTX 4050) no generaliza | Documentar hardware de referencia; no prometer números en GPUs distintas. |
| Tests de integración requieren hardware GPU | Separar tests `#[ignore]` de hardware; correr en CI con runner Windows + GPU o localmente. |

## 5. Métricas de éxito (criterios de "nivel Midulive")

1. **Funcional:** stream real a ≥2 destinos (horizontal + vertical) durante 30 min sin crash, con audio y chat.
2. **Resiliencia:** recuperación automática ante corte de red y cierre de juego, verificada por tests de integración.
3. **Rendimiento:** cumple todos los presupuestos de §Fase 0.5 en el hardware de referencia (RTX 4050).
4. **Calidad:** `cargo test` + `pnpm test` en verde; `cargo audit`/`pnpm audit` sin críticos; documentación de benchmarks.
5. **UX:** importación de una escena OBS real funcional; atajos de teclado; i18n es/en.

## 6. Primer paso inmediato (próxima sesión)

No empezar por Fase 1 sin Fase 0. El primer commit debe ser:

- [ ] Crear `src-tauri/crates/platform/Cargo.toml` y mover un primer FFI (ej. `GetSystemPowerStatus`) como prueba del patrón, con test unitario.
- [ ] Crear `docs/audit/2026-12-09-implementation-status.md`.
- [ ] Añadir `criterion` y un benchmark trivial para validar el harness.

A partir de ahí, Fase 1 tarea por tarea con TDD (test fallido → implementación → test verde → commit).
