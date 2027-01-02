use serde::{Deserialize, Serialize};

use crate::known_vendor::KnownVendor;

/// Which vendors accept a capability or parameter of an API format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ExtensionScope {
    /// Part of the API format itself.
    Standard,
    /// Extension of the listed vendors.
    Vendors(Vec<KnownVendor>),
    /// Extension that many compatible endpoints accept.
    Generic,
    /// Field that newer models of the API format replace or reject.
    Legacy,
}

/// Compile-time form of an [`ExtensionScope`] in the static catalogs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogScope {
    /// Becomes [`ExtensionScope::Standard`].
    Standard,
    /// Becomes [`ExtensionScope::Vendors`].
    Vendors(&'static [KnownVendor]),
    /// Becomes [`ExtensionScope::Generic`].
    Generic,
    /// Becomes [`ExtensionScope::Legacy`].
    Legacy,
}

impl CatalogScope {
    /// Converts the compile-time scope into an owned [`ExtensionScope`].
    #[must_use]
    pub fn to_extension_scope(self) -> ExtensionScope {
        match self {
            Self::Standard => ExtensionScope::Standard,
            Self::Vendors(vendors) => ExtensionScope::Vendors(vendors.to_vec()),
            Self::Generic => ExtensionScope::Generic,
            Self::Legacy => ExtensionScope::Legacy,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::param_catalog_data::{CAPABILITY_CATALOG, PARAM_CATALOG};

    use super::*;

    #[test]
    fn catalog_scopes_convert_to_the_tagged_wire_form() -> Result<(), serde_json::Error> {
        for (scope, wire) in [
            (CatalogScope::Standard, json!({ "case": "standard" })),
            (
                CatalogScope::Vendors(&[
                    KnownVendor::Openai,
                    KnownVendor::Anthropic,
                    KnownVendor::Gemini,
                    KnownVendor::Deepseek,
                    KnownVendor::Glm,
                    KnownVendor::Kimi,
                    KnownVendor::Qwen,
                ]),
                json!({
                    "case": "vendors",
                    "value": ["openai", "anthropic", "gemini", "deepseek", "glm", "kimi", "qwen"]
                }),
            ),
            (CatalogScope::Generic, json!({ "case": "generic" })),
            (CatalogScope::Legacy, json!({ "case": "legacy" })),
        ] {
            let owned = scope.to_extension_scope();
            assert_eq!(serde_json::to_value(&owned)?, wire);
            assert_eq!(serde_json::from_value::<ExtensionScope>(wire)?, owned);
        }
        Ok(())
    }

    #[test]
    fn vendor_scopes_name_each_vendor_once() {
        let scopes = CAPABILITY_CATALOG
            .iter()
            .map(|entry| entry.scope)
            .chain(PARAM_CATALOG.iter().map(|entry| entry.scope));
        for scope in scopes {
            if let CatalogScope::Vendors(vendors) = scope {
                assert!(!vendors.is_empty(), "a vendor scope names a vendor");
                for (index, vendor) in vendors.iter().enumerate() {
                    assert!(!vendors[..index].contains(vendor), "{vendors:?}");
                }
            }
        }
    }
}
