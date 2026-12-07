use anchor_lint::{Context, Rule};

/// Base points per rule (SPEC 3.3): an account without a CHECK comment is the
/// most serious, a possible panic the least.
pub const BASE_R3: u32 = 5;
pub const BASE_R2: u32 = 4;
pub const BASE_R1: u32 = 3;

/// Added when the finding is inside a public instruction handler.
pub const HANDLER_POINTS: u32 = 3;

/// Added when the flagged expression mentions a money-like name.
pub const MONEY_POINTS: u32 = 3;

/// Minimum score for High priority (SPEC 3.3: 9 or more).
pub const PRIORITY_HIGH_MIN: u32 = 9;

/// Minimum score for Medium priority (SPEC 3.3: 6 to 8).
pub const PRIORITY_MEDIUM_MIN: u32 = 6;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Priority {
    High,
    Medium,
    Low,
}

impl Priority {
    pub fn label(self) -> &'static str {
        match self {
            Self::High => "High",
            Self::Medium => "Medium",
            Self::Low => "Low",
        }
    }
}

pub fn priority_from_score(score: u32) -> Priority {
    if score >= PRIORITY_HIGH_MIN {
        Priority::High
    } else if score >= PRIORITY_MEDIUM_MIN {
        Priority::Medium
    } else {
        Priority::Low
    }
}

/// One named part of a score, shown to the reader so the result can be disputed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reason {
    pub label: &'static str,
    pub points: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scored {
    pub score: u32,
    pub priority: Priority,
    pub reasons: Vec<Reason>,
}

fn base_reason(rule: Rule) -> Reason {
    match rule {
        Rule::R1 => Reason {
            label: "R1 may panic",
            points: BASE_R1,
        },
        Rule::R2 => Reason {
            label: "R2 unchecked arithmetic",
            points: BASE_R2,
        },
        Rule::R3 => Reason {
            label: "R3 account without CHECK comment",
            points: BASE_R3,
        },
    }
}

/// Score = sum of the reasons. No hidden parts: `score == sum(reasons.points)`.
pub fn score_finding(rule: Rule, context: &Context) -> Scored {
    let mut reasons = vec![base_reason(rule)];
    if context.is_handler {
        reasons.push(Reason {
            label: "inside a public instruction handler",
            points: HANDLER_POINTS,
        });
    }
    if context.money_name {
        reasons.push(Reason {
            label: "money-like name",
            points: MONEY_POINTS,
        });
    }
    let score = reasons.iter().map(|r| r.points).sum();
    Scored {
        score,
        priority: priority_from_score(score),
        reasons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(is_handler: bool, money_name: bool) -> Context {
        Context {
            fn_name: Some("f".into()),
            is_handler,
            money_name,
        }
    }

    #[test]
    fn test_score_parts_add_up() {
        for rule in [Rule::R1, Rule::R2, Rule::R3] {
            for (h, m) in [(false, false), (true, false), (false, true), (true, true)] {
                let s = score_finding(rule, &ctx(h, m));
                assert_eq!(s.score, s.reasons.iter().map(|r| r.points).sum::<u32>());
            }
        }
    }

    #[test]
    fn test_handler_money_is_high_helper_is_low() {
        let high = score_finding(Rule::R2, &ctx(true, true));
        assert_eq!((high.score, high.priority), (10, Priority::High));
        let low = score_finding(Rule::R2, &ctx(false, false));
        assert_eq!((low.score, low.priority), (4, Priority::Low));
    }

    #[test]
    fn test_priority_boundaries() {
        assert_eq!(priority_from_score(5), Priority::Low);
        assert_eq!(priority_from_score(6), Priority::Medium);
        assert_eq!(priority_from_score(8), Priority::Medium);
        assert_eq!(priority_from_score(9), Priority::High);
    }
}
