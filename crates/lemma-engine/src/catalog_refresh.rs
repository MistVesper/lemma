/// Whether an engine refreshes its model catalog from models.dev.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogRefresh {
    /// Refreshes in the background when the engine opens, two hours after each success, and ten
    /// minutes after each failure.
    Background,
    /// Sends no request to models.dev; new models get the bundled or cached metadata.
    Disabled,
}
