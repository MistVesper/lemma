#![deny(clippy::wildcard_enum_match_arm)]

use crate::client_failure::ClientFailure;
use crate::rewind::Rewind;
use crate::surface_status::SurfacePhase;

/// How far the surface has got with its session. Only a loaded session can be rewound.
#[derive(Debug)]
pub(super) enum Lifecycle {
    /// No load has been answered since the surface was created or closed, so it is unknown
    /// whether this client controls the session.
    Opening,
    /// The messages are loaded.
    Ready {
        /// The pending rewind.
        rewind: Option<Rewind>,
    },
    /// The last load failed.
    LoadFailed(ClientFailure),
    /// A load is on its way after one that failed.
    Retrying,
}

impl Lifecycle {
    pub(super) fn phase(&self) -> SurfacePhase {
        match self {
            Self::Opening | Self::Retrying => SurfacePhase::Loading,
            Self::Ready { .. } => SurfacePhase::Ready,
            Self::LoadFailed(failure) => SurfacePhase::LoadFailed(failure.clone()),
        }
    }

    pub(super) fn is_ready(&self) -> bool {
        matches!(self, Self::Ready { .. })
    }

    pub(super) fn is_loading(&self) -> bool {
        matches!(self, Self::Opening | Self::Retrying)
    }

    pub(super) fn is_rewinding(&self) -> bool {
        matches!(self, Self::Ready { rewind: Some(_) })
    }

    pub(super) fn take_rewind(&mut self) -> Option<Rewind> {
        match self {
            Self::Ready { rewind } => rewind.take(),
            Self::Opening | Self::LoadFailed(_) | Self::Retrying => None,
        }
    }
}
