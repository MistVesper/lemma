use std::collections::HashMap;

/// One provider models.dev lists, with the context windows it publishes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryProvider {
    /// API base URL models.dev lists for the provider; empty when it lists none.
    pub api_url: String,
    /// Context window in tokens per model id; ids without a usable window are absent.
    pub context_windows: HashMap<String, u32>,
}

/// The context windows models.dev publishes, grouped by provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextWindowRegistry {
    /// Every provider models.dev lists.
    pub providers: Vec<RegistryProvider>,
}

impl ContextWindowRegistry {
    /// The context window published for `model_id` by the providers whose API host
    /// matches `base_url`, falling back to every provider listing `model_id`; the
    /// most frequent value wins and a tie goes to the larger one.
    ///
    /// `None` means no provider lists `model_id`.
    #[must_use]
    pub fn context_window(&self, base_url: &str, model_id: &str) -> Option<u32> {
        let host = host_of(base_url);
        let listed = |provider: &RegistryProvider| provider.context_windows.get(model_id).copied();
        if let Some(host) = host {
            let scoped = self
                .providers
                .iter()
                .filter(|provider| {
                    host_of(&provider.api_url)
                        .is_some_and(|candidate| candidate.eq_ignore_ascii_case(host))
                })
                .filter_map(listed);
            if let Some(window) = most_frequent(scoped) {
                return Some(window);
            }
        }
        most_frequent(self.providers.iter().filter_map(listed))
    }
}

fn most_frequent(windows: impl Iterator<Item = u32>) -> Option<u32> {
    let mut counts: HashMap<u32, usize> = HashMap::new();
    for window in windows {
        *counts.entry(window).or_default() += 1;
    }
    counts
        .into_iter()
        .max_by(|(left_window, left_count), (right_window, right_count)| {
            left_count
                .cmp(right_count)
                .then(left_window.cmp(right_window))
        })
        .map(|(window, _)| window)
}

/// The authority of `url` without its userinfo, port included; `None` when `url`
/// names no host. Callers compare hosts case-insensitively.
fn host_of(url: &str) -> Option<&str> {
    let after_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
    let end = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    let authority = &after_scheme[..end];
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    (!host.is_empty()).then_some(host)
}
