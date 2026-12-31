use std::process::ExitCode;

use wincon::adl::{ADL_PMLOG_TEMPERATURE_CPU, AdapterError, AdapterReport, AdlReport};

const PMLOG_SUPPORT_GET: &str = "ADL2_Adapter_PMLog_Support_Get";

#[derive(Debug, PartialEq, Eq)]
enum CpuSensorSupport {
    Supported,
    Unsupported,
    Unknown,
}

fn main() -> ExitCode {
    match wincon::adl::probe() {
        Ok(report) => {
            print_report(&report);
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("ADL probe failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn print_report(report: &AdlReport) {
    if report.adapters.is_empty() {
        println!("ADL did not report any adapters.");
        return;
    }

    for adapter in &report.adapters {
        print_adapter(adapter);
    }
}

fn print_adapter(adapter: &AdapterReport) {
    println!("{} (ADL adapter {})", adapter.name, adapter.index);

    match cpu_sensor_support(adapter) {
        CpuSensorSupport::Supported => println!("  ADL CPU temperature sensor: supported"),
        CpuSensorSupport::Unsupported => println!("  ADL CPU temperature sensor: not supported"),
        CpuSensorSupport::Unknown => {
            println!("  ADL CPU temperature sensor: unknown (support query failed)")
        }
    }

    if adapter.supported_sensor_ids.is_empty() {
        println!("  ADL reported no supported PMLog sensors.");
    } else {
        println!("  Supported PMLog sensor IDs:");
        for sensor_id in &adapter.supported_sensor_ids {
            println!("    {sensor_id}");
        }
    }

    if adapter.raw_sensor_values.is_empty() {
        println!("  No PMLog sensor values were read.");
    } else {
        println!("  Raw PMLog sensor values:");
        for reading in &adapter.raw_sensor_values {
            println!("    sensor {}: {}", reading.sensor_id, reading.value);
        }
    }

    for error in &adapter.errors {
        eprintln!("  Adapter query failed: {error}");
    }
}

fn cpu_sensor_support(adapter: &AdapterReport) -> CpuSensorSupport {
    if adapter.errors.iter().any(|error| {
        matches!(
            error,
            AdapterError::InvalidSensorList
                | AdapterError::Call {
                    operation: PMLOG_SUPPORT_GET,
                    ..
                }
        )
    }) {
        return CpuSensorSupport::Unknown;
    }

    if adapter
        .supported_sensor_ids
        .contains(&ADL_PMLOG_TEMPERATURE_CPU)
    {
        CpuSensorSupport::Supported
    } else {
        CpuSensorSupport::Unsupported
    }
}

#[cfg(test)]
mod tests {
    use super::{CpuSensorSupport, PMLOG_SUPPORT_GET, cpu_sensor_support};
    use wincon::adl::{ADL_PMLOG_TEMPERATURE_CPU, AdapterError, AdapterReport};

    fn adapter(sensor_ids: Vec<u16>, errors: Vec<AdapterError>) -> AdapterReport {
        AdapterReport {
            index: 0,
            name: "test adapter".to_string(),
            supported_sensor_ids: sensor_ids,
            raw_sensor_values: Vec::new(),
            errors,
        }
    }

    #[test]
    fn reports_unknown_when_support_query_fails() {
        let report = adapter(
            Vec::new(),
            vec![AdapterError::Call {
                operation: PMLOG_SUPPORT_GET,
                status: -1,
            }],
        );
        assert_eq!(cpu_sensor_support(&report), CpuSensorSupport::Unknown);
    }

    #[test]
    fn reports_unsupported_when_successful_query_omits_cpu_sensor() {
        let report = adapter(Vec::new(), Vec::new());
        assert_eq!(cpu_sensor_support(&report), CpuSensorSupport::Unsupported);
    }

    #[test]
    fn reports_supported_when_cpu_sensor_is_listed() {
        let report = adapter(vec![ADL_PMLOG_TEMPERATURE_CPU], Vec::new());
        assert_eq!(cpu_sensor_support(&report), CpuSensorSupport::Supported);
    }
}
