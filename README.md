# wincon

Rust Windows bindings to various sources to get temperature data.

[<img src="https://img.shields.io/crates/v/wincon.svg?style=flat-square" alt="crates.io link">](https://crates.io/crates/wincon)
[<img src="https://docs.rs/wincon/badge.svg" alt="Documentation">](https://docs.rs/wincon)

## Usage

An example of usage:

```rust
use wincon::{BuildStatus, ProviderId, ProviderReport, RuntimeStatus};

let selected = [ProviderId::Adl];

for provider in wincon::providers()
    .into_iter()
    .filter(|provider| selected.contains(&provider.id))
{
    if provider.build_status != BuildStatus::Enabled {
        println!("{:?}: {:?}", provider.id, provider.build_status);
        continue;
    }

    match provider.check_runtime() {
        RuntimeStatus::Available => {}
        status => {
            println!("{:?}: {status:?}", provider.id);
            continue;
        }
    }

    match provider.probe()? {
        ProviderReport::Adl(report) => println!("ADL adapters: {}", report.adapters.len()),
        ProviderReport::D3dkmt(report) => {
            println!("D3DKMT adapters: {}", report.adapters.len())
        }
    }
}
```

Each provider is included as a separate feature, and can be disabled on compile.

## Licensing

`wincon` is dual-licensed under Apache 2.0 and MIT. Use the one that works for you.

## Thanks

Inspired by [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor).
