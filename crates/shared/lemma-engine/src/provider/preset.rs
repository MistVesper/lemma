use crate::model::ApiFormat;
use crate::provider::{ProviderModel, ProviderView};

/// A provider built into the catalog; users set only its key, enabled flag, and default format.
pub(crate) struct PredefinedProvider {
    pub(crate) identifier: &'static str,
    name: &'static str,
    /// Served formats with their base URLs, in listing order.
    formats: &'static [(ApiFormat, &'static str)],
    pub(crate) default_api_format: ApiFormat,
    /// Model ids with their tool-calling support.
    models: &'static [(&'static str, bool)],
}

pub(crate) const CATALOG: &[PredefinedProvider] = &[PredefinedProvider {
    identifier: "deepseek",
    name: "DeepSeek",
    formats: &[
        (ApiFormat::Anthropic, "https://api.deepseek.com/anthropic"),
        (ApiFormat::OpenAiCompatible, "https://api.deepseek.com"),
    ],
    default_api_format: ApiFormat::Anthropic,
    models: &[("deepseek-flash", true), ("deepseek-v4-pro", true)],
}];

pub(crate) fn find(identifier: &str) -> Option<&'static PredefinedProvider> {
    CATALOG.iter().find(|preset| preset.identifier == identifier)
}

impl PredefinedProvider {
    pub(crate) fn base_url(&self, api_format: ApiFormat) -> Option<&'static str> {
        self.formats.iter().find(|(format, _)| *format == api_format).map(|(_, base_url)| *base_url)
    }

    /// A model the catalog does not list calls tools.
    pub(crate) fn tool_calling(&self, model: &str) -> bool {
        self.models.iter().find(|(id, _)| *id == model).is_none_or(|(_, tool_calling)| *tool_calling)
    }

    /// Completes a stored row's view with the catalog's name, formats, and models.
    pub(crate) fn view(&self, stored: ProviderView) -> ProviderView {
        let models = self.models.iter().map(|&(id, tool_calling)| ProviderModel { id: id.to_owned(), tool_calling });
        ProviderView {
            name: self.name.to_owned(),
            api_formats: self.formats.iter().map(|(format, _)| *format).collect(),
            models: models.collect(),
            ..stored
        }
    }
}
