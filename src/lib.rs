//! Windows temperature collection.

use std::{error::Error, fmt};

pub mod adl;
pub mod d3dkmt;

/// A provider that can collect temperature data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProviderId {
    /// AMD Display Library PMLog.
    Adl,
    /// Windows D3DKMT adapter performance data.
    D3dkmt,
}

/// Whether a provider is included for the current target and feature set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildStatus {
    /// The provider feature is enabled and the current target supports it.
    Enabled,
    /// The provider's Cargo feature is disabled.
    FeatureDisabled,
    /// The feature is enabled, but the current target is not supported.
    UnsupportedPlatform,
}

/// Result of checking whether a provider can initialize at runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeStatus {
    /// The provider-specific runtime check succeeded.
    ///
    /// This does not guarantee that the provider reports sensors.
    Available,
    /// The provider could not load or initialize.
    Unavailable(String),
    /// Runtime availability was not checked because the provider is not built.
    NotChecked,
}

/// Metadata for a temperature provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderInfo {
    /// The provider identifier.
    pub id: ProviderId,
    /// Whether this build includes the provider.
    pub build_status: BuildStatus,
}

impl ProviderInfo {
    /// Checks runtime availability for this provider.
    ///
    /// This check may load and initialize a driver-provided library or query a
    /// Windows API. It does not collect temperatures or guarantee that sensors
    /// are available.
    pub fn check_runtime(&self) -> RuntimeStatus {
        if self.build_status != BuildStatus::Enabled {
            return RuntimeStatus::NotChecked;
        }

        match self.id {
            ProviderId::Adl => match adl::check_available() {
                Ok(()) => RuntimeStatus::Available,
                Err(error) => RuntimeStatus::Unavailable(error.to_string()),
            },
            ProviderId::D3dkmt => match d3dkmt::check_available() {
                Ok(()) => RuntimeStatus::Available,
                Err(error) => RuntimeStatus::Unavailable(error.to_string()),
            },
        }
    }

    /// Collects data with this provider.
    pub fn probe(&self) -> Result<ProviderReport, ProviderError> {
        match self.build_status {
            BuildStatus::Enabled => {}
            BuildStatus::FeatureDisabled => {
                return Err(ProviderError::FeatureDisabled(self.id));
            }
            BuildStatus::UnsupportedPlatform => {
                return Err(ProviderError::UnsupportedPlatform(self.id));
            }
        }

        match self.id {
            ProviderId::Adl => adl::probe()
                .map(ProviderReport::Adl)
                .map_err(ProviderError::Adl),
            ProviderId::D3dkmt => d3dkmt::probe()
                .map(ProviderReport::D3dkmt)
                .map_err(ProviderError::D3dkmt),
        }
    }
}

/// Results returned by provider probes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderReport {
    /// ADL PMLog diagnostics.
    Adl(adl::AdlReport),
    /// D3DKMT adapter temperatures.
    D3dkmt(d3dkmt::D3dkmtReport),
}

/// An error returned while probing a selected provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderError {
    /// The provider's Cargo feature is disabled.
    FeatureDisabled(ProviderId),
    /// The provider does not support the current platform.
    UnsupportedPlatform(ProviderId),
    /// The ADL provider failed.
    Adl(adl::AdlError),
    /// The D3DKMT provider failed.
    D3dkmt(d3dkmt::D3dkmtError),
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FeatureDisabled(provider) => {
                write!(f, "the {provider:?} provider feature is disabled")
            }
            Self::UnsupportedPlatform(provider) => {
                write!(
                    f,
                    "the {provider:?} provider is not supported on this platform"
                )
            }
            Self::Adl(error) => write!(f, "{error}"),
            Self::D3dkmt(error) => write!(f, "{error}"),
        }
    }
}

impl Error for ProviderError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Adl(error) => Some(error),
            Self::D3dkmt(error) => Some(error),
            Self::FeatureDisabled(_) | Self::UnsupportedPlatform(_) => None,
        }
    }
}

/// Lists known providers and their build support.
///
/// This function does not load libraries or initialize providers. Filter this
/// list first, then call [`ProviderInfo::check_runtime`] or
/// [`ProviderInfo::probe`] only for providers that the application selected.
pub fn providers() -> Vec<ProviderInfo> {
    let adl_build_status = if cfg!(all(windows, feature = "adl")) {
        BuildStatus::Enabled
    } else if cfg!(feature = "adl") {
        BuildStatus::UnsupportedPlatform
    } else {
        BuildStatus::FeatureDisabled
    };

    let d3dkmt_build_status = if cfg!(all(windows, feature = "d3dkmt")) {
        BuildStatus::Enabled
    } else if cfg!(feature = "d3dkmt") {
        BuildStatus::UnsupportedPlatform
    } else {
        BuildStatus::FeatureDisabled
    };

    vec![
        ProviderInfo {
            id: ProviderId::Adl,
            build_status: adl_build_status,
        },
        ProviderInfo {
            id: ProviderId::D3dkmt,
            build_status: d3dkmt_build_status,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::{BuildStatus, ProviderError, ProviderId, ProviderInfo, RuntimeStatus, providers};

    #[test]
    fn catalog_reports_adl_build_support() {
        let provider = providers()
            .into_iter()
            .find(|provider| provider.id == ProviderId::Adl)
            .expect("ADL is a known provider");

        #[cfg(not(feature = "adl"))]
        assert_eq!(provider.build_status, BuildStatus::FeatureDisabled);

        #[cfg(all(feature = "adl", not(windows)))]
        assert_eq!(provider.build_status, BuildStatus::UnsupportedPlatform);

        #[cfg(all(feature = "adl", windows))]
        assert_eq!(provider.build_status, BuildStatus::Enabled);
    }

    #[test]
    fn catalog_reports_d3dkmt_build_support() {
        let provider = providers()
            .into_iter()
            .find(|provider| provider.id == ProviderId::D3dkmt)
            .expect("D3DKMT is a known provider");

        #[cfg(not(feature = "d3dkmt"))]
        assert_eq!(provider.build_status, BuildStatus::FeatureDisabled);

        #[cfg(all(feature = "d3dkmt", not(windows)))]
        assert_eq!(provider.build_status, BuildStatus::UnsupportedPlatform);

        #[cfg(all(feature = "d3dkmt", windows))]
        assert_eq!(provider.build_status, BuildStatus::Enabled);
    }

    #[test]
    fn runtime_check_skips_providers_that_are_not_built() {
        let provider = ProviderInfo {
            id: ProviderId::Adl,
            build_status: BuildStatus::FeatureDisabled,
        };

        assert_eq!(provider.check_runtime(), RuntimeStatus::NotChecked);
    }

    #[test]
    fn probe_reports_when_provider_feature_is_disabled() {
        let provider = ProviderInfo {
            id: ProviderId::Adl,
            build_status: BuildStatus::FeatureDisabled,
        };

        assert_eq!(
            provider.probe(),
            Err(ProviderError::FeatureDisabled(ProviderId::Adl))
        );
    }

    #[test]
    fn probe_reports_when_provider_platform_is_unsupported() {
        let provider = ProviderInfo {
            id: ProviderId::Adl,
            build_status: BuildStatus::UnsupportedPlatform,
        };

        assert_eq!(
            provider.probe(),
            Err(ProviderError::UnsupportedPlatform(ProviderId::Adl))
        );
    }

    #[test]
    fn d3dkmt_probe_reports_when_provider_feature_is_disabled() {
        let provider = ProviderInfo {
            id: ProviderId::D3dkmt,
            build_status: BuildStatus::FeatureDisabled,
        };

        assert_eq!(
            provider.probe(),
            Err(ProviderError::FeatureDisabled(ProviderId::D3dkmt))
        );
    }
}
