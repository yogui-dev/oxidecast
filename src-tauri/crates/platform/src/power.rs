//! Estado de energía del sistema: si hay corriente alterna, nivel de batería y si
//! Windows está en modo de bajo consumo. Base para la telemetría de salud (Fase 3).

use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

/// Error al consultar el estado de energía.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PowerError {
    /// La llamada al sistema falló.
    SystemCallFailed,
}

impl std::fmt::Display for PowerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SystemCallFailed => write!(f, "no se pudo consultar el estado de energía del sistema"),
        }
    }
}

impl std::error::Error for PowerError {}

/// Estado de energía tipado y seguro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerStatus {
    /// `true` si el equipo está conectado a la corriente alterna.
    pub on_ac_power: bool,
    /// Porcentaje de batería (0..=100), o `None` si no hay batería / no se conoce.
    pub battery_percent: Option<u8>,
    /// `true` si Windows está en modo de bajo consumo (limita GPU/CPU).
    pub low_power_mode: bool,
}

/// Consulta el estado de energía del sistema.
///
/// # Safety
/// La única operación `unsafe` es la llamada a `GetSystemPowerStatus`, que escribe
/// en un `SYSTEM_POWER_STATUS` válido en la pila. El resto es seguro.
pub fn get_power_status() -> Result<PowerStatus, PowerError> {
    // SAFETY: `status` es una variable local válida; la API sólo escribe en ella.
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe {
        GetSystemPowerStatus(&mut status).map_err(|_| PowerError::SystemCallFailed)?;
    }

    // AC: 0 = batería, 1 = CA, 255 = desconocido.
    let on_ac_power = status.ACLineStatus == 1;

    // BatteryLifePercent: 0..=100, 255 = desconocido.
    let battery_percent = match status.BatteryLifePercent {
        255 => None,
        p => Some(p),
    };

    // BatteryFlag bit 4 (8? no). Windows no expone "low power mode" directamente aquí;
    // se aproxima: batería <= 20% y sin CA. La detección real de "Low Power Mode"
    // se añadirá en Fase 3 vía GetSystemPowerStatusEx / PowerGetActiveScheme.
    let low_power_mode = !on_ac_power && battery_percent.map(|p| p <= 20).unwrap_or(false);

    Ok(PowerStatus {
        on_ac_power,
        battery_percent,
        low_power_mode,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_power_status_returns_valid_range() {
        let status = get_power_status().expect("debe poder consultar el estado de energía");
        if let Some(p) = status.battery_percent {
            assert!(p <= 100, "porcentaje de batería fuera de rango: {p}");
        }
    }

    #[test]
    fn low_power_mode_requires_no_ac_power() {
        let status = get_power_status().expect("debe poder consultar el estado de energía");
        if status.low_power_mode {
            assert!(!status.on_ac_power, "low power mode implica sin CA");
        }
    }
}
