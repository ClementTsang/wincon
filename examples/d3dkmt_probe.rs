use std::process::ExitCode;

fn main() -> ExitCode {
    match wincon::d3dkmt::probe() {
        Ok(report) => {
            if report.adapters.is_empty() {
                println!("D3DKMT did not report any adapters.");
                return ExitCode::SUCCESS;
            }

            let mut failed = false;
            for adapter in report.adapters {
                println!(
                    "GPU adapter LUID {:08x}:{:08x}",
                    adapter.id.high_part, adapter.id.low_part
                );

                match (adapter.powered_on, adapter.temperature_deci_celsius) {
                    (Some(true), Some(temperature)) => {
                        println!("  Main temperature: {:.1} C", f64::from(temperature) / 10.0);
                    }
                    (Some(false), None) => {
                        println!("  Adapter is powered off; no temperature is reported.");
                    }
                    _ => {
                        println!("  No temperature was reported.");
                    }
                }

                for error in &adapter.errors {
                    eprintln!("  Adapter query failed: {error}");
                }
                failed |= !adapter.errors.is_empty();
            }

            if failed {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(error) => {
            eprintln!("D3DKMT probe failed: {error}");
            ExitCode::FAILURE
        }
    }
}
