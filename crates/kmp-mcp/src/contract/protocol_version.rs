//! The MCP revisions this server implements, and which one answers a client.
//!
//! `2025-03-26` is left out on purpose: that revision obliges a server to
//! receive JSON-RPC batches, which no other one does and this server does not.

/// One MCP revision, oldest first, so the order is the order of the dates.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ProtocolVersion {
    November2024,
    June2025,
    November2025,
    /// Stateless: no `initialize`, every request carries its own version.
    July2026,
}

impl ProtocolVersion {
    /// The revision a stateless request may declare.
    pub const STATELESS: Self = Self::July2026;

    /// Newest first, the order a client is told them in.
    pub const SUPPORTED: [Self; 4] = [
        Self::July2026,
        Self::November2025,
        Self::June2025,
        Self::November2024,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::November2024 => "2024-11-05",
            Self::June2025 => "2025-06-18",
            Self::November2025 => "2025-11-25",
            Self::July2026 => "2026-07-28",
        }
    }

    /// The supported revision with this exact name.
    pub fn named(name: &str) -> Option<Self> {
        Self::SUPPORTED
            .into_iter()
            .find(|version| version.as_str() == name)
    }

    /// Whether the revision opens with an `initialize` handshake.
    pub fn has_handshake(self) -> bool {
        self < Self::STATELESS
    }

    /// The revision that answers an `initialize`: the one requested when it is
    /// supported, otherwise the newest that is not newer than it, because a
    /// client is likelier to speak an older revision than one it never saw.
    /// A client older than all of them, or that names none, gets the oldest.
    pub fn negotiate(requested: Option<&str>) -> Self {
        requested
            .and_then(|requested| {
                Self::SUPPORTED
                    .into_iter()
                    .filter(|version| version.has_handshake())
                    .find(|version| version.as_str() <= requested)
            })
            .unwrap_or(Self::November2024)
    }

    /// The names of [`Self::SUPPORTED`], as the wire carries them.
    pub fn supported_names() -> [&'static str; 4] {
        Self::SUPPORTED.map(Self::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::ProtocolVersion;

    #[test]
    fn a_supported_handshake_revision_is_answered_with_itself() {
        for name in ["2024-11-05", "2025-06-18", "2025-11-25"] {
            assert_eq!(ProtocolVersion::negotiate(Some(name)).as_str(), name);
        }
    }

    #[test]
    fn any_other_revision_gets_the_nearest_older_one() {
        for (requested, answered) in [
            // Batches are required there and not served here.
            (Some("2025-03-26"), "2024-11-05"),
            // Stateless revisions have no handshake to answer.
            (Some("2026-07-28"), "2025-11-25"),
            (Some("2099-01-01"), "2025-11-25"),
            (Some("2024-10-07"), "2024-11-05"),
            (None, "2024-11-05"),
        ] {
            assert_eq!(
                ProtocolVersion::negotiate(requested).as_str(),
                answered,
                "{requested:?}"
            );
        }
    }

    #[test]
    fn revisions_are_named_exactly_and_told_newest_first() {
        assert_eq!(
            ProtocolVersion::named("2026-07-28"),
            Some(ProtocolVersion::STATELESS)
        );
        assert_eq!(ProtocolVersion::named("2025-03-26"), None);
        let names = ProtocolVersion::supported_names();
        assert!(names.windows(2).all(|pair| pair[0] > pair[1]), "{names:?}");
    }
}
