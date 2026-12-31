//! Windows D3DKMT adapter temperature readings.
//!
//! The provider reports the driver-provided main adapter temperature in
//! tenths of a degree Celsius.
//!
//! ## References
//!
//! - [Microsoft D3DKMT adapter enumeration](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/d3dkmthk/nf-d3dkmthk-d3dkmtenumadapters2)
//! - [Microsoft D3DKMT adapter information](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/d3dkmthk/ns-d3dkmthk-_d3dkmt_adapterinfo)
//! - [Microsoft D3DKMT adapter performance data](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/d3dkmthk/ns-d3dkmthk-_d3dkmt_adapter_perfdata)
//! - [Microsoft D3DKMT adapter performance data capabilities](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/d3dkmthk/ns-d3dkmthk-_d3dkmt_adapter_perfdatacaps)

use std::{error::Error, fmt};

/// A Windows adapter identifier that is unique until the system restarts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AdapterId {
    /// The low part of the adapter LUID.
    pub low_part: u32,
    /// The high part of the adapter LUID.
    pub high_part: i32,
}

/// D3DKMT temperature reports for enumerated adapters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3dkmtReport {
    /// One report for each enumerated adapter.
    pub adapters: Vec<AdapterReport>,
}

/// D3DKMT temperature report for one adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterReport {
    /// The adapter LUID.
    pub id: AdapterId,
    /// The physical adapter index queried within this adapter.
    pub physical_adapter_index: u32,
    /// The adapter power state, when the performance query succeeded.
    pub powered_on: Option<bool>,
    /// The raw temperature in tenths of a degree Celsius.
    ///
    /// This is `None` when the adapter is powered off or its query failed.
    pub temperature_deci_celsius: Option<u32>,
    /// Errors that occurred while querying or closing this adapter.
    pub errors: Vec<AdapterError>,
}

/// An error encountered while collecting data for one adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdapterError {
    /// D3DKMT returned a null adapter handle.
    NullHandle,
    /// The driver rejected the performance data query.
    QueryPerformanceData(i32),
    /// D3DKMT could not close the adapter handle.
    CloseAdapter(i32),
    /// The performance data structure size does not fit the D3DKMT ABI.
    InvalidDataSize,
}

impl fmt::Display for AdapterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NullHandle => write!(f, "D3DKMT returned a null adapter handle"),
            Self::QueryPerformanceData(status) => {
                write!(
                    f,
                    "D3DKMT performance query failed with NTSTATUS {status:#x}"
                )
            }
            Self::CloseAdapter(status) => {
                write!(f, "D3DKMT adapter close failed with NTSTATUS {status:#x}")
            }
            Self::InvalidDataSize => {
                write!(f, "D3DKMT performance data structure size is invalid")
            }
        }
    }
}

impl Error for AdapterError {}

/// An error that prevented D3DKMT adapter collection from completing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum D3dkmtError {
    /// D3DKMT temperature collection is only available on Windows with its feature enabled.
    UnsupportedPlatform,
    /// D3DKMT adapter enumeration failed.
    EnumerateAdapters(i32),
    /// D3DKMT returned more adapters than the supplied buffer can hold.
    InvalidAdapterCount { reported: u32, capacity: usize },
    /// Memory allocation for the adapter list failed.
    Allocation(String),
    /// D3DKMT could not close an adapter handle during availability detection.
    CloseAdapter(i32),
}

impl fmt::Display for D3dkmtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedPlatform => {
                write!(
                    f,
                    "D3DKMT collection requires Windows and the d3dkmt feature"
                )
            }
            Self::EnumerateAdapters(status) => {
                write!(
                    f,
                    "D3DKMT adapter enumeration failed with NTSTATUS {status:#x}"
                )
            }
            Self::InvalidAdapterCount { reported, capacity } => write!(
                f,
                "D3DKMT reported {reported} adapters for a buffer with capacity {capacity}"
            ),
            Self::Allocation(error) => {
                write!(f, "could not allocate the D3DKMT adapter list: {error}")
            }
            Self::CloseAdapter(status) => {
                write!(f, "D3DKMT adapter close failed with NTSTATUS {status:#x}")
            }
        }
    }
}

impl Error for D3dkmtError {}

/// Queries the main temperature reported for each graphics adapter.
///
/// The `d3dkmt` feature is opt-in. A successful query does not guarantee that
/// every driver reports a temperature. Reports retain adapter LUIDs as
/// stable-within-session identifiers for source selection and de-duplication.
pub fn probe() -> Result<D3dkmtReport, D3dkmtError> {
    #[cfg(all(windows, feature = "d3dkmt"))]
    {
        windows::probe()
    }

    #[cfg(not(all(windows, feature = "d3dkmt")))]
    {
        Err(D3dkmtError::UnsupportedPlatform)
    }
}

pub(crate) fn check_available() -> Result<(), D3dkmtError> {
    #[cfg(all(windows, feature = "d3dkmt"))]
    {
        windows::check_available()
    }

    #[cfg(not(all(windows, feature = "d3dkmt")))]
    {
        Err(D3dkmtError::UnsupportedPlatform)
    }
}

#[cfg(all(windows, feature = "d3dkmt"))]
mod windows {
    use std::{ffi::c_void, mem::size_of};

    use windows::{
        Wdk::Graphics::Direct3D::{
            D3DKMT_ADAPTER_PERFDATA, D3DKMT_ADAPTERINFO, D3DKMT_CLOSEADAPTER, D3DKMT_ENUMADAPTERS2,
            D3DKMT_QUERYADAPTERINFO, D3DKMTCloseAdapter, D3DKMTEnumAdapters2,
            D3DKMTQueryAdapterInfo, KMTQAITYPE_ADAPTERPERFDATA,
        },
        Win32::Foundation::LUID,
    };

    use super::{AdapterError, AdapterId, AdapterReport, D3dkmtError, D3dkmtReport};

    struct AdapterHandle(Option<u32>);

    impl AdapterHandle {
        fn close(&mut self) -> Result<(), AdapterError> {
            let Some(handle) = self.0 else {
                return Ok(());
            };
            let close = D3DKMT_CLOSEADAPTER { hAdapter: handle };
            let status = unsafe { D3DKMTCloseAdapter(&close) };
            if status.0 < 0 {
                return Err(AdapterError::CloseAdapter(status.0));
            }
            self.0 = None;
            Ok(())
        }
    }

    impl Drop for AdapterHandle {
        fn drop(&mut self) {
            let _ = self.close();
        }
    }

    struct EnumeratedAdapter {
        id: AdapterId,
        handle: AdapterHandle,
    }

    fn enumerate_adapters() -> Result<Vec<EnumeratedAdapter>, D3dkmtError> {
        let mut count_query = D3DKMT_ENUMADAPTERS2::default();
        let status = unsafe { D3DKMTEnumAdapters2(&mut count_query) };
        if status.0 < 0 {
            return Err(D3dkmtError::EnumerateAdapters(status.0));
        }

        let capacity = count_query.NumAdapters as usize;
        if capacity == 0 {
            return Ok(Vec::new());
        }

        let mut adapter_infos = Vec::new();
        adapter_infos
            .try_reserve_exact(capacity)
            .map_err(|error| D3dkmtError::Allocation(error.to_string()))?;
        adapter_infos.resize_with(capacity, D3DKMT_ADAPTERINFO::default);

        let mut query = D3DKMT_ENUMADAPTERS2 {
            NumAdapters: count_query.NumAdapters,
            pAdapters: adapter_infos.as_mut_ptr(),
        };
        let status = unsafe { D3DKMTEnumAdapters2(&mut query) };
        let mut adapters: Vec<_> = adapter_infos
            .into_iter()
            .take(capacity)
            .map(|info| EnumeratedAdapter {
                id: luid_to_id(info.AdapterLuid),
                handle: AdapterHandle((info.hAdapter != 0).then_some(info.hAdapter)),
            })
            .collect();

        if status.0 < 0 {
            return Err(D3dkmtError::EnumerateAdapters(status.0));
        }
        if query.NumAdapters as usize > capacity {
            return Err(D3dkmtError::InvalidAdapterCount {
                reported: query.NumAdapters,
                capacity,
            });
        }
        adapters.truncate(query.NumAdapters as usize);
        Ok(adapters)
    }

    fn luid_to_id(luid: LUID) -> AdapterId {
        AdapterId {
            low_part: luid.LowPart,
            high_part: luid.HighPart,
        }
    }

    fn query_performance_data(
        handle: u32,
        physical_adapter_index: u32,
    ) -> Result<D3DKMT_ADAPTER_PERFDATA, AdapterError> {
        let mut data = D3DKMT_ADAPTER_PERFDATA {
            PhysicalAdapterIndex: physical_adapter_index,
            ..Default::default()
        };
        let data_size = u32::try_from(size_of::<D3DKMT_ADAPTER_PERFDATA>())
            .map_err(|_| AdapterError::InvalidDataSize)?;
        let mut query = D3DKMT_QUERYADAPTERINFO {
            hAdapter: handle,
            Type: KMTQAITYPE_ADAPTERPERFDATA,
            pPrivateDriverData: (&mut data as *mut D3DKMT_ADAPTER_PERFDATA).cast::<c_void>(),
            PrivateDriverDataSize: data_size,
        };
        let status = unsafe { D3DKMTQueryAdapterInfo(&mut query) };
        if status.0 < 0 {
            return Err(AdapterError::QueryPerformanceData(status.0));
        }
        Ok(data)
    }

    pub(super) fn probe() -> Result<D3dkmtReport, D3dkmtError> {
        let adapters = enumerate_adapters()?;
        let mut reports = Vec::with_capacity(adapters.len());

        for mut adapter in adapters {
            let mut report = AdapterReport {
                id: adapter.id,
                physical_adapter_index: 0,
                powered_on: None,
                temperature_deci_celsius: None,
                errors: Vec::new(),
            };

            match adapter.handle.0 {
                Some(handle) => match query_performance_data(handle, 0) {
                    Ok(data) => {
                        let powered_on = data.PowerStateOverride != 0;
                        report.powered_on = Some(powered_on);
                        if powered_on {
                            report.temperature_deci_celsius = Some(data.Temperature);
                        }
                    }
                    Err(error) => report.errors.push(error),
                },
                None => report.errors.push(AdapterError::NullHandle),
            }

            if let Err(error) = adapter.handle.close() {
                report.errors.push(error);
            }
            reports.push(report);
        }

        Ok(D3dkmtReport { adapters: reports })
    }

    pub(super) fn check_available() -> Result<(), D3dkmtError> {
        let mut adapters = enumerate_adapters()?;
        let mut first_error = None;
        for adapter in &mut adapters {
            if let Err(AdapterError::CloseAdapter(status)) = adapter.handle.close()
                && first_error.is_none()
            {
                first_error = Some(status);
            }
        }

        match first_error {
            Some(status) => Err(D3dkmtError::CloseAdapter(status)),
            None => Ok(()),
        }
    }
}
