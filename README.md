# wincon

Rust Windows bindings to various sources to get temperature data.

## ADL diagnostic

The ADL probe reports supported PMLog sensor identifiers and raw readings. It
does not convert readings to Celsius or guarantee that the CPU sensor is
available.

Run the diagnostic on Windows with the AMD graphics driver installed:

```sh
cargo run --example adl_probe --features adl
```

The probe loads the driver-installed ADL DLL from the Windows system directory.
It does not bundle the DLL.

The same API is available to library users with the optional `adl` feature:

```rust
let report = wincon::adl::probe()?;
```

## Licensing

`wincon` is dual-licensed under Apache 2.0 and MIT. Use the one that works for you.

## Thanks

Inspired by [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor).
