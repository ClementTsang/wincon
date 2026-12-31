//! AMD Display Library (ADL) Power Management Logging diagnostics.
//!
//! The probe reports ADL sensor identifiers and raw driver values.
//!
//! ## References
//!
//! - [AMD ADL documentation](https://gpuopen-librariesandsdks.github.io/adl/)
//! - [AMD ADL PMLog sample](https://github.com/GPUOpen-LibrariesAndSDKs/display-library/blob/master/Sample/PMLog/PMLog.cpp)
//! - [AMD ADL Overdrive8 / PMLog APIs](https://gpuopen-librariesandsdks.github.io/adl/overdrive8_8h.html)
//! - [Microsoft `LoadLibraryExW` documentation](https://learn.microsoft.com/en-us/windows/win32/api/libloaderapi/nf-libloaderapi-loadlibraryexw)

use std::{error::Error, fmt};

#[cfg(any(test, all(windows, feature = "adl")))]
const SENSOR_END: u16 = 0;

/// ADL PMLog identifier for `ADL_PMLOG_TEMPERATURE_CPU`.
pub const ADL_PMLOG_TEMPERATURE_CPU: u16 = 32;

/// Results from probing AMD adapters through the ADL PMLog API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdlReport {
    /// Adapters enumerated by ADL.
    pub adapters: Vec<AdapterReport>,
}

/// Diagnostic results for one adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterReport {
    /// The ADL adapter index.
    pub index: i32,
    /// The adapter name reported by ADL.
    pub name: String,
    /// PMLog sensor identifiers reported as supported by ADL.
    pub supported_sensor_ids: Vec<u16>,
    /// Raw PMLog values returned for supported sensors.
    pub raw_sensor_values: Vec<RawSensorValue>,
    /// Errors encountered while querying this adapter.
    pub errors: Vec<AdapterError>,
}

/// A raw value reported for one ADL PMLog sensor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawSensorValue {
    /// The ADL PMLog sensor identifier.
    pub sensor_id: u16,
    /// The raw value reported by the driver, without unit conversion.
    pub value: u32,
}

/// An error encountered while collecting data for an adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdapterError {
    /// An ADL operation returned a failure status.
    Call {
        /// The ADL operation that failed.
        operation: &'static str,
        /// The status returned by ADL.
        status: i32,
    },
    /// ADL returned a sensor list without its required terminator.
    InvalidSensorList,
    /// ADL returned a sensor identifier outside the SDK's integer range.
    InvalidSensorId(u32),
    /// PMLog started without returning a readable data buffer.
    MissingLogBuffer,
    /// The PMLog buffer did not contain any sensor values.
    NoSensorData,
}

impl fmt::Display for AdapterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Call { operation, status } => {
                write!(f, "{operation} failed with ADL status {status}")
            }
            Self::InvalidSensorList => {
                write!(f, "ADL returned a sensor list without a terminator")
            }
            Self::InvalidSensorId(sensor_id) => {
                write!(f, "ADL returned an invalid sensor identifier {sensor_id}")
            }
            Self::MissingLogBuffer => write!(f, "ADL returned a null PMLog buffer"),
            Self::NoSensorData => write!(f, "ADL returned no PMLog sensor data"),
        }
    }
}

impl Error for AdapterError {}

/// An error that prevented the ADL probe from completing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdlError {
    /// ADL probing is only available on Windows.
    UnsupportedPlatform,
    /// The driver-provided ADL DLL could not be loaded.
    LibraryUnavailable {
        /// The DLL name selected for this process architecture.
        library: &'static str,
        /// The Windows loader error.
        detail: String,
    },
    /// A required ADL entry point was not exported by the loaded DLL.
    MissingSymbol(&'static str),
    /// An ADL operation failed before per-adapter collection could start.
    Call {
        /// The ADL operation that failed.
        operation: &'static str,
        /// The status returned by ADL.
        status: i32,
    },
    /// ADL returned an invalid adapter count.
    InvalidAdapterCount(i32),
    /// ADL reported successful initialization but returned a null context.
    NullContext,
    /// ADL could not destroy the context or unload its library.
    Cleanup(String),
}

impl fmt::Display for AdlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedPlatform => write!(f, "ADL probing is only supported on Windows"),
            Self::LibraryUnavailable { library, detail } => {
                write!(
                    f,
                    "could not load {library} from the Windows system directory: {detail}"
                )
            }
            Self::MissingSymbol(symbol) => {
                write!(f, "the loaded ADL DLL does not export {symbol}")
            }
            Self::Call { operation, status } => {
                write!(f, "{operation} failed with ADL status {status}")
            }
            Self::InvalidAdapterCount(count) => {
                write!(f, "ADL returned an invalid adapter count: {count}")
            }
            Self::NullContext => write!(f, "ADL returned a null context after initialization"),
            Self::Cleanup(detail) => write!(f, "ADL cleanup failed: {detail}"),
        }
    }
}

impl Error for AdlError {}

/// Probes ADL PMLog sensors on the available AMD adapters.
///
/// The driver-provided ADL DLL is loaded at runtime and is not bundled by this
/// crate. Successful results retain raw values and sensor identifiers; no
/// Celsius conversion is performed.
pub fn probe() -> Result<AdlReport, AdlError> {
    #[cfg(all(windows, feature = "adl"))]
    {
        windows::probe()
    }

    #[cfg(not(all(windows, feature = "adl")))]
    {
        Err(AdlError::UnsupportedPlatform)
    }
}

pub(crate) fn check_available() -> Result<(), AdlError> {
    #[cfg(all(windows, feature = "adl"))]
    {
        windows::check_available()
    }

    #[cfg(not(all(windows, feature = "adl")))]
    {
        Err(AdlError::UnsupportedPlatform)
    }
}

#[cfg(any(test, all(windows, feature = "adl")))]
fn parse_sensor_ids(raw_sensor_ids: &[u16]) -> Result<Vec<u16>, AdapterError> {
    let end = raw_sensor_ids
        .iter()
        .position(|sensor_id| *sensor_id == SENSOR_END)
        .ok_or(AdapterError::InvalidSensorList)?;

    Ok(raw_sensor_ids[..end].to_vec())
}

#[cfg(any(test, all(windows, feature = "adl")))]
fn parse_raw_values(
    raw_values: &[[u32; 2]],
    supported_sensor_ids: &[u16],
) -> Result<Vec<RawSensorValue>, AdapterError> {
    let mut readings = Vec::new();
    let mut found_terminator = false;

    for [raw_sensor_id, value] in raw_values {
        if *raw_sensor_id == u32::from(SENSOR_END) {
            found_terminator = true;
            break;
        }

        let sensor_id = u16::try_from(*raw_sensor_id)
            .map_err(|_| AdapterError::InvalidSensorId(*raw_sensor_id))?;
        if supported_sensor_ids.contains(&sensor_id) {
            readings.push(RawSensorValue {
                sensor_id,
                value: *value,
            });
        }
    }

    if !found_terminator {
        return Err(AdapterError::NoSensorData);
    }
    if readings.is_empty() {
        return Err(AdapterError::NoSensorData);
    }

    Ok(readings)
}

#[cfg(all(windows, feature = "adl"))]
mod windows {
    use std::{
        ffi::{c_char, c_void},
        mem::{align_of, size_of, transmute},
        ptr::{self, null_mut},
        thread,
        time::Duration,
    };

    use windows::{
        Win32::{
            Foundation::{FreeLibrary, HMODULE},
            System::{
                LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
                Memory::{GetProcessHeap, HEAP_FLAGS, HeapAlloc},
            },
        },
        core::{s, w},
    };

    use super::{
        ADL_PMLOG_TEMPERATURE_CPU, AdapterError, AdapterReport, AdlError, AdlReport,
        RawSensorValue, parse_raw_values, parse_sensor_ids,
    };

    const ADL_OK: i32 = 0;
    const ADL_MAX_ADAPTERS: i32 = 250;
    const PMLOG_MAX_SENSORS: usize = 256;
    const PMLOG_SAMPLE_RATE_MS: u32 = 500;

    type AdlContext = *mut c_void;
    type AdlDeviceHandle = u32;
    type AdlMalloc = unsafe extern "system" fn(i32) -> *mut c_void;
    type MainControlCreate = unsafe extern "C" fn(AdlMalloc, i32, *mut AdlContext) -> i32;
    type MainControlDestroy = unsafe extern "C" fn(AdlContext) -> i32;
    type AdapterNumberOfAdaptersGet = unsafe extern "C" fn(AdlContext, *mut i32) -> i32;
    type AdapterInfoGet = unsafe extern "C" fn(AdlContext, *mut AdapterInfo, i32) -> i32;
    type PmLogSupportGet = unsafe extern "C" fn(AdlContext, i32, *mut PmLogSupportInfo) -> i32;
    type PmLogDeviceCreate = unsafe extern "C" fn(AdlContext, i32, *mut AdlDeviceHandle) -> i32;
    type PmLogDeviceDestroy = unsafe extern "C" fn(AdlContext, AdlDeviceHandle) -> i32;
    type PmLogStart = unsafe extern "C" fn(
        AdlContext,
        i32,
        *mut PmLogStartInput,
        *mut PmLogStartOutput,
        AdlDeviceHandle,
    ) -> i32;
    type PmLogStop = unsafe extern "C" fn(AdlContext, i32, AdlDeviceHandle) -> i32;

    #[repr(C)]
    struct AdapterInfo {
        size: i32,
        adapter_index: i32,
        udid: [c_char; 256],
        bus_number: i32,
        device_number: i32,
        function_number: i32,
        vendor_id: i32,
        adapter_name: [c_char; 256],
        display_name: [c_char; 256],
        present: i32,
        exists: i32,
        driver_path: [c_char; 256],
        driver_path_ext: [c_char; 256],
        pnp_string: [c_char; 256],
        os_display_index: i32,
    }

    #[repr(C)]
    struct PmLogSupportInfo {
        sensor_ids: [u16; PMLOG_MAX_SENSORS],
        reserved: [i32; 16],
    }

    #[repr(C)]
    struct PmLogStartInput {
        sensor_ids: [u16; PMLOG_MAX_SENSORS],
        sample_rate_ms: u32,
        reserved: [i32; 15],
    }

    #[repr(C)]
    union PmLogAddress {
        pointer: *mut c_void,
        pointer_as_u64: u64,
    }

    #[repr(C)]
    struct PmLogStartOutput {
        address: PmLogAddress,
        reserved: [i32; 14],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct PmLogData {
        version: u32,
        active_sample_rate: u32,
        last_updated: u64,
        values: [[u32; 2]; PMLOG_MAX_SENSORS],
        reserved: [u32; 256],
    }

    struct AdlLibrary(Option<HMODULE>);

    impl AdlLibrary {
        fn load() -> Result<(Self, &'static str), AdlError> {
            let (dll_name, library_name) = if cfg!(target_pointer_width = "64") {
                (w!("atiadlxx.dll"), "atiadlxx.dll")
            } else {
                (w!("atiadlxy.dll"), "atiadlxy.dll")
            };

            let module = unsafe { LoadLibraryExW(dll_name, None, LOAD_LIBRARY_SEARCH_SYSTEM32) }
                .map_err(|error| AdlError::LibraryUnavailable {
                    library: library_name,
                    detail: error.to_string(),
                })?;

            Ok((Self(Some(module)), library_name))
        }

        fn close(&mut self) -> Result<(), AdlError> {
            let Some(module) = self.0.take() else {
                return Ok(());
            };

            unsafe { FreeLibrary(module) }.map_err(|error| AdlError::Cleanup(error.to_string()))
        }
    }

    impl Drop for AdlLibrary {
        fn drop(&mut self) {
            if let Some(module) = self.0.take() {
                let _ = unsafe { FreeLibrary(module) };
            }
        }
    }

    struct AdlApi {
        main_control_create: MainControlCreate,
        main_control_destroy: MainControlDestroy,
        adapter_number_of_adapters_get: AdapterNumberOfAdaptersGet,
        adapter_info_get: AdapterInfoGet,
        pmlog_support_get: PmLogSupportGet,
        pmlog_device_create: PmLogDeviceCreate,
        pmlog_device_destroy: PmLogDeviceDestroy,
        pmlog_start: PmLogStart,
        pmlog_stop: PmLogStop,
    }

    impl AdlApi {
        unsafe fn load(module: HMODULE) -> Result<Self, AdlError> {
            macro_rules! load_function {
                ($name:literal, $function_type:ty) => {{
                    let function = unsafe { GetProcAddress(module, s!($name)) }
                        .ok_or(AdlError::MissingSymbol($name))?;
                    let address = function as *const ();
                    unsafe { transmute::<*const (), $function_type>(address) }
                }};
            }

            Ok(Self {
                main_control_create: load_function!("ADL2_Main_Control_Create", MainControlCreate),
                main_control_destroy: load_function!(
                    "ADL2_Main_Control_Destroy",
                    MainControlDestroy
                ),
                adapter_number_of_adapters_get: load_function!(
                    "ADL2_Adapter_NumberOfAdapters_Get",
                    AdapterNumberOfAdaptersGet
                ),
                adapter_info_get: load_function!("ADL2_Adapter_AdapterInfo_Get", AdapterInfoGet),
                pmlog_support_get: load_function!(
                    "ADL2_Adapter_PMLog_Support_Get",
                    PmLogSupportGet
                ),
                pmlog_device_create: load_function!(
                    "ADL2_Device_PMLog_Device_Create",
                    PmLogDeviceCreate
                ),
                pmlog_device_destroy: load_function!(
                    "ADL2_Device_PMLog_Device_Destroy",
                    PmLogDeviceDestroy
                ),
                pmlog_start: load_function!("ADL2_Adapter_PMLog_Start", PmLogStart),
                pmlog_stop: load_function!("ADL2_Adapter_PMLog_Stop", PmLogStop),
            })
        }
    }

    struct AdlSession {
        library: AdlLibrary,
        api: AdlApi,
        context: AdlContext,
    }

    impl AdlSession {
        fn new() -> Result<Self, AdlError> {
            let (library, _) = AdlLibrary::load()?;
            let api = unsafe { AdlApi::load(library.0.expect("loaded ADL module")) }?;
            let mut context = null_mut();
            let status = unsafe { (api.main_control_create)(adl_allocate, 1, &mut context) };
            if status != ADL_OK {
                return Err(AdlError::Call {
                    operation: "ADL2_Main_Control_Create",
                    status,
                });
            }
            if context.is_null() {
                return Err(AdlError::NullContext);
            }

            Ok(Self {
                library,
                api,
                context,
            })
        }

        fn collect(&self) -> Result<AdlReport, AdlError> {
            let mut adapter_count = 0;
            let status = unsafe {
                (self.api.adapter_number_of_adapters_get)(self.context, &mut adapter_count)
            };
            if status != ADL_OK {
                return Err(AdlError::Call {
                    operation: "ADL2_Adapter_NumberOfAdapters_Get",
                    status,
                });
            }
            if !(0..=ADL_MAX_ADAPTERS).contains(&adapter_count) {
                return Err(AdlError::InvalidAdapterCount(adapter_count));
            }

            let mut adapters: Vec<AdapterInfo> = (0..adapter_count)
                .map(|_| unsafe { std::mem::zeroed() })
                .collect();
            if !adapters.is_empty() {
                for adapter in &mut adapters {
                    adapter.size = size_of::<AdapterInfo>() as i32;
                }

                let buffer_size = size_of::<AdapterInfo>() * adapters.len();
                let buffer_size = i32::try_from(buffer_size)
                    .map_err(|_| AdlError::InvalidAdapterCount(adapter_count))?;
                let status = unsafe {
                    (self.api.adapter_info_get)(self.context, adapters.as_mut_ptr(), buffer_size)
                };
                if status != ADL_OK {
                    return Err(AdlError::Call {
                        operation: "ADL2_Adapter_AdapterInfo_Get",
                        status,
                    });
                }
            }

            Ok(AdlReport {
                adapters: adapters
                    .into_iter()
                    .map(|adapter| self.collect_adapter(adapter))
                    .collect(),
            })
        }

        fn collect_adapter(&self, adapter: AdapterInfo) -> AdapterReport {
            let mut report = AdapterReport {
                index: adapter.adapter_index,
                name: decode_c_string(&adapter.adapter_name),
                supported_sensor_ids: Vec::new(),
                raw_sensor_values: Vec::new(),
                errors: Vec::new(),
            };
            if report.name.is_empty() {
                report.name = format!("Adapter {}", report.index);
            }

            let mut support_info: PmLogSupportInfo = unsafe { std::mem::zeroed() };
            let status = unsafe {
                (self.api.pmlog_support_get)(self.context, adapter.adapter_index, &mut support_info)
            };
            if status != ADL_OK {
                report.errors.push(AdapterError::Call {
                    operation: "ADL2_Adapter_PMLog_Support_Get",
                    status,
                });
                return report;
            }

            report.supported_sensor_ids = match parse_sensor_ids(&support_info.sensor_ids) {
                Ok(sensor_ids) => sensor_ids,
                Err(error) => {
                    report.errors.push(error);
                    return report;
                }
            };
            if report.supported_sensor_ids.is_empty() {
                return report;
            }

            let mut device = match PmLogDevice::create(self, adapter.adapter_index) {
                Ok(device) => device,
                Err(error) => {
                    report.errors.push(error);
                    return report;
                }
            };
            let mut pmlog = match PmLog::start(
                self,
                adapter.adapter_index,
                device.handle,
                &report.supported_sensor_ids,
            ) {
                Ok(pmlog) => pmlog,
                Err(error) => {
                    report.errors.push(error);
                    if let Err(cleanup_error) = device.close() {
                        report.errors.push(cleanup_error);
                    }
                    return report;
                }
            };

            match pmlog.read(&report.supported_sensor_ids) {
                Ok(readings) => report.raw_sensor_values = readings,
                Err(error) => report.errors.push(error),
            }
            if let Err(error) = pmlog.stop() {
                report.errors.push(error);
            }
            drop(pmlog);
            if let Err(error) = device.close() {
                report.errors.push(error);
            }

            report
        }

        fn close(mut self) -> Result<(), AdlError> {
            let status = unsafe { (self.api.main_control_destroy)(self.context) };
            self.context = null_mut();
            if status != ADL_OK {
                return Err(AdlError::Call {
                    operation: "ADL2_Main_Control_Destroy",
                    status,
                });
            }

            self.library.close()
        }
    }

    impl Drop for AdlSession {
        fn drop(&mut self) {
            if !self.context.is_null() {
                let _ = unsafe { (self.api.main_control_destroy)(self.context) };
                self.context = null_mut();
            }
        }
    }

    struct PmLogDevice<'a> {
        session: &'a AdlSession,
        handle: AdlDeviceHandle,
    }

    impl<'a> PmLogDevice<'a> {
        fn create(session: &'a AdlSession, adapter_index: i32) -> Result<Self, AdapterError> {
            let mut handle = 0;
            let status = unsafe {
                (session.api.pmlog_device_create)(session.context, adapter_index, &mut handle)
            };
            if status != ADL_OK {
                return Err(AdapterError::Call {
                    operation: "ADL2_Device_PMLog_Device_Create",
                    status,
                });
            }

            Ok(Self { session, handle })
        }

        fn close(&mut self) -> Result<(), AdapterError> {
            if self.handle == 0 {
                return Ok(());
            }

            let handle = self.handle;
            let status =
                unsafe { (self.session.api.pmlog_device_destroy)(self.session.context, handle) };
            if status != ADL_OK {
                return Err(AdapterError::Call {
                    operation: "ADL2_Device_PMLog_Device_Destroy",
                    status,
                });
            }
            self.handle = 0;
            Ok(())
        }
    }

    impl Drop for PmLogDevice<'_> {
        fn drop(&mut self) {
            if self.handle != 0 {
                let _ = unsafe {
                    (self.session.api.pmlog_device_destroy)(self.session.context, self.handle)
                };
                self.handle = 0;
            }
        }
    }

    struct PmLog<'a> {
        session: &'a AdlSession,
        adapter_index: i32,
        device_handle: AdlDeviceHandle,
        data: *const PmLogData,
        active: bool,
    }

    impl<'a> PmLog<'a> {
        fn start(
            session: &'a AdlSession,
            adapter_index: i32,
            device_handle: AdlDeviceHandle,
            supported_sensor_ids: &[u16],
        ) -> Result<Self, AdapterError> {
            let mut input: PmLogStartInput = unsafe { std::mem::zeroed() };
            input.sensor_ids[..supported_sensor_ids.len()].copy_from_slice(supported_sensor_ids);
            input.sample_rate_ms = PMLOG_SAMPLE_RATE_MS;

            let mut output: PmLogStartOutput = unsafe { std::mem::zeroed() };
            let status = unsafe {
                (session.api.pmlog_start)(
                    session.context,
                    adapter_index,
                    &mut input,
                    &mut output,
                    device_handle,
                )
            };
            if status != ADL_OK {
                return Err(AdapterError::Call {
                    operation: "ADL2_Adapter_PMLog_Start",
                    status,
                });
            }

            let data = unsafe { output.address.pointer.cast::<PmLogData>() };
            let pmlog = Self {
                session,
                adapter_index,
                device_handle,
                data,
                active: true,
            };
            if data.is_null() {
                return Err(AdapterError::MissingLogBuffer);
            }
            if data.cast::<u8>().align_offset(align_of::<PmLogData>()) != 0 {
                return Err(AdapterError::MissingLogBuffer);
            }

            Ok(pmlog)
        }

        fn read(&self, supported_sensor_ids: &[u16]) -> Result<Vec<RawSensorValue>, AdapterError> {
            thread::sleep(Duration::from_millis(u64::from(PMLOG_SAMPLE_RATE_MS)));

            let data = unsafe { ptr::read_volatile(self.data) };
            parse_raw_values(&data.values, supported_sensor_ids)
        }

        fn stop(&mut self) -> Result<(), AdapterError> {
            if !self.active {
                return Ok(());
            }

            let status = unsafe {
                (self.session.api.pmlog_stop)(
                    self.session.context,
                    self.adapter_index,
                    self.device_handle,
                )
            };
            if status != ADL_OK {
                return Err(AdapterError::Call {
                    operation: "ADL2_Adapter_PMLog_Stop",
                    status,
                });
            }
            self.active = false;
            Ok(())
        }
    }

    impl Drop for PmLog<'_> {
        fn drop(&mut self) {
            if self.active {
                let _ = unsafe {
                    (self.session.api.pmlog_stop)(
                        self.session.context,
                        self.adapter_index,
                        self.device_handle,
                    )
                };
                self.active = false;
            }
        }
    }

    unsafe extern "system" fn adl_allocate(size: i32) -> *mut c_void {
        if size <= 0 {
            return null_mut();
        }
        let Ok(heap) = (unsafe { GetProcessHeap() }) else {
            return null_mut();
        };
        unsafe { HeapAlloc(heap, HEAP_FLAGS(0), size as usize) }
    }

    fn decode_c_string(buffer: &[c_char]) -> String {
        let end = buffer
            .iter()
            .position(|character| *character == 0)
            .unwrap_or(buffer.len());
        let bytes = buffer[..end]
            .iter()
            .map(|character| *character as u8)
            .collect::<Vec<_>>();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    pub(super) fn probe() -> Result<AdlReport, AdlError> {
        let session = AdlSession::new()?;
        let report = session.collect()?;
        session.close()?;
        Ok(report)
    }

    pub(super) fn check_available() -> Result<(), AdlError> {
        AdlSession::new()?.close()
    }

    const _: () = {
        assert!(size_of::<PmLogSupportInfo>() == 256 * 2 + 16 * 4);
        assert!(size_of::<PmLogStartInput>() == 256 * 2 + 4 + 15 * 4);
        assert!(size_of::<PmLogStartOutput>() == 8 + 14 * 4);
        assert!(size_of::<PmLogData>() == 8 + 8 + 256 * 2 * 4 + 256 * 4);
        assert!(ADL_PMLOG_TEMPERATURE_CPU < PMLOG_MAX_SENSORS as u16);
    };
}

#[cfg(test)]
mod tests {
    use super::{AdapterError, RawSensorValue, parse_raw_values, parse_sensor_ids};

    #[test]
    fn parses_supported_sensor_ids_until_terminator() {
        assert_eq!(parse_sensor_ids(&[8, 32, 0, 0]), Ok(vec![8, 32]));
    }

    #[test]
    fn rejects_sensor_lists_without_terminator() {
        assert_eq!(
            parse_sensor_ids(&[8, 32]),
            Err(AdapterError::InvalidSensorList)
        );
    }

    #[test]
    fn parses_only_supported_raw_values_and_preserves_zero() {
        let raw = [[32, 0], [8, 74000], [0, 0], [9, 1]];
        assert_eq!(
            parse_raw_values(&raw, &[32, 8]),
            Ok(vec![
                RawSensorValue {
                    sensor_id: 32,
                    value: 0,
                },
                RawSensorValue {
                    sensor_id: 8,
                    value: 74000,
                },
            ])
        );
    }

    #[test]
    fn rejects_raw_value_buffers_without_data_or_terminator() {
        assert_eq!(
            parse_raw_values(&[[0, 0]], &[32]),
            Err(AdapterError::NoSensorData)
        );
        assert_eq!(
            parse_raw_values(&[[32, 74000]], &[32]),
            Err(AdapterError::NoSensorData)
        );
    }

    #[cfg(not(all(windows, feature = "adl")))]
    #[test]
    fn probe_reports_unsupported_without_adl_feature_or_on_non_windows() {
        assert_eq!(super::probe(), Err(super::AdlError::UnsupportedPlatform));
    }
}
