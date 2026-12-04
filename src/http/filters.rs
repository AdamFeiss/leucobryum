use crate::models::{AgentRun, RunState};

/// Every whitespace separated term of `query` must appear somewhere in `fields`, ignoring case.
pub fn matches_text(fields: &[&str], query: &str) -> bool {
    let haystack = fields.join("\n").to_lowercase();
    query
        .split_whitespace()
        .all(|term| haystack.contains(&term.to_lowercase()))
}

pub fn clean(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|v| !v.is_empty())
}

/// The state choices of the runs page. `Attention` is everything that waits for the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunFilter {
    Attention,
    Active,
    Queued,
    Paused,
    Failed,
    Completed,
    Cancelled,
}

impl RunFilter {
    pub const ALL: [(RunFilter, &'static str); 7] = [
        (Self::Attention, "attention"),
        (Self::Active, "active"),
        (Self::Queued, "queued"),
        (Self::Paused, "paused"),
        (Self::Failed, "failed"),
        (Self::Completed, "completed"),
        (Self::Cancelled, "cancelled"),
    ];

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|(_, name)| *name == value)
            .map(|(filter, _)| *filter)
    }

    pub fn matches(self, run: &AgentRun) -> bool {
        match self {
            Self::Attention => run.state == RunState::WaitingInput || (run.stalled && !run.state.is_terminal()),
            Self::Active => run.state.is_active(),
            Self::Queued => run.state == RunState::Approved,
            Self::Paused => run.state == RunState::Paused,
            Self::Failed => run.state == RunState::Failed,
            Self::Completed => run.state == RunState::Completed,
            Self::Cancelled => run.state == RunState::Cancelled,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_term_must_match_ignoring_case() {
        assert!(matches_text(&["AUGDEV-1", "Fix Login"], "login augdev"));
        assert!(!matches_text(&["AUGDEV-1", "Fix Login"], "login other"));
        assert!(matches_text(&["x"], "   "));
    }

    #[test]
    fn blank_values_are_dropped() {
        assert_eq!(clean(&Some("  a ".into())), Some("a"));
        assert_eq!(clean(&Some("  ".into())), None);
        assert_eq!(clean(&None), None);
    }

    #[test]
    fn filter_names_round_trip() {
        for (filter, name) in RunFilter::ALL {
            assert_eq!(RunFilter::parse(name), Some(filter));
        }
        assert_eq!(RunFilter::parse("nope"), None);
    }
}
