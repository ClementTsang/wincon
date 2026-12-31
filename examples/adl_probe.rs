use std::process::ExitCode;

use wincon::adl::{ADL_PMLOG_TEMPERATURE_CPU, AdapterReport, AdlReport};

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

    if adapter
        .supported_sensor_ids
        .contains(&ADL_PMLOG_TEMPERATURE_CPU)
    {
        println!("  ADL CPU temperature sensor: supported");
    } else {
        println!("  ADL CPU temperature sensor: not supported");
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
