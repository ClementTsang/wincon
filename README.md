# wincon

Rust Windows bindings to various sources to get temperature data.

## ADL diagnostic

The ADL probe reports supported PMLog sensor identifiers and raw readings. It
does not convert readings to Celsius or guarantee that the CPU sensor is
available.

Run the diagnostic on Windows with the AMD graphics driver installed:

```sh
cargo run --example adl_probe
```

The probe loads the driver-installed ADL DLL from the Windows system directory.
It does not bundle the DLL.
The `adl` provider is enabled by default. Use `--no-default-features` to
disable it.

The same API is available to library users with the optional `adl` feature:

```rust
let report = wincon::adl::probe()?;
```

## Provider discovery and selection

The provider catalog reports whether a provider is enabled for the current
build. Filter the catalog before checking or probing providers. Runtime checks
may load and initialize driver libraries, but they do not confirm sensor
support.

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
    }
}
```

The `adl` feature enables the ADL provider and its Windows dependency. Future
providers will have separate features.

## Licensing

`wincon` is dual-licensed under Apache 2.0 and MIT. Use the one that works for you.

## Thanks

Inspired by [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor).
