//! Harness de medición mínimo (Fase 0.3) sin dependencias externas.
//!
//! Ejecutar con: `cargo run --example bench_power --manifest-path src-tauri/Cargo.toml --release`
//!
//! Establece una línea base de latencia para `platform::power::get_power_status`.
//! Cuando se añada `criterion`, migrar este ejemplo a `benches/`.

use oxidecast_lib::platform::power::get_power_status;
use std::time::Instant;

fn main() {
    const ITERATIONS: u32 = 100_000;

    // Calentamiento.
    for _ in 0..1_000 {
        let _ = get_power_status();
    }

    let start = Instant::now();
    for _ in 0..ITERATIONS {
        let _ = get_power_status();
    }
    let elapsed = start.elapsed();

    let ns_per_call = elapsed.as_nanos() as f64 / ITERATIONS as f64;
    println!("get_power_status: {} iteraciones en {:?}", ITERATIONS, elapsed);
    println!("  latencia media: {:.2} ns/llamada", ns_per_call);
    println!("  throughput: {:.0} llamadas/s", 1e9 / ns_per_call);
}
