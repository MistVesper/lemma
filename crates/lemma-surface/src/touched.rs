/// What a change can alter on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Touched {
    /// Whether a turn may look different.
    pub(crate) turns: bool,
    pub(crate) detail: DetailReach,
}

/// Which inspected steps a change can alter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum DetailReach {
    None,
    /// Steps still streaming.
    Live,
    Any,
}

impl Touched {
    pub(crate) const NOTHING: Self = Self {
        turns: false,
        detail: DetailReach::None,
    };
    pub(crate) const TURNS: Self = Self {
        turns: true,
        detail: DetailReach::None,
    };
    pub(crate) const LIVE_DETAIL: Self = Self {
        turns: false,
        detail: DetailReach::Live,
    };
    pub(crate) const DETAIL: Self = Self {
        turns: false,
        detail: DetailReach::Any,
    };
    pub(crate) const ALL: Self = Self {
        turns: true,
        detail: DetailReach::Any,
    };

    pub(crate) fn and(self, other: Self) -> Self {
        Self {
            turns: self.turns || other.turns,
            detail: self.detail.max(other.detail),
        }
    }
}
