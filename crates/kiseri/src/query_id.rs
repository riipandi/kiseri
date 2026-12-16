//! Mirrors Kysely's `util/query-id.ts`.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(1);

/// Identifies one query across plugins, the compiler, and its result.
///
/// Kysely mints a random string; a counter is cheaper and keeps ids predictable in tests.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct QueryId(pub(crate) u64);

impl QueryId {
    /// Mints an id no other call in this process has returned.
    ///
    /// Since v0.1.0.
    pub fn new() -> Self {
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// Writes the id as its number, the same one the `tracing` event carries.
///
/// Since v0.1.0.
impl fmt::Display for QueryId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl Default for QueryId {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::QueryId;

    #[test]
    fn ids_are_distinct() {
        assert_ne!(QueryId::new(), QueryId::new());
    }

    #[test]
    fn display_is_the_number() {
        let id = QueryId(42);
        assert_eq!(id.to_string(), "42");
        assert_eq!(format!("{id:>4}"), "  42");
    }
}
