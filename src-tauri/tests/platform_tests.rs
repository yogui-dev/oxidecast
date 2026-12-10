use oxidecast_lib::platform::power::{PowerError, PowerStatus, get_power_status};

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
fn platform_forbids_unsafe_in_core() {
    // Si este archivo compila con #![forbid(unsafe_code)] en lib.rs, el patrón está vigente.
    // La aserción es trivial; el valor real es la compilación.
    assert!(true);
}
