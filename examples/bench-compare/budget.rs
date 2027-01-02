//! Whether purr met its performance budget.

use crossterm::style::Stylize;
use serde::Serialize;

use super::hyperfine::ToolSummary;

/// Soft budget for purr's median wall time; missing it warns rather than fails.
const SOFT_BUDGET_MS: f64 = 25.0;

#[derive(Debug, PartialEq, Serialize)]
pub(super) struct BudgetVerdict {
    pub(super) purr_median_ms: f64,
    pub(super) fastfetch_median_ms: Option<f64>,
    pub(super) beats_fastfetch: Outcome,
    pub(super) soft_budget_ms: f64,
    pub(super) within_soft_budget: Outcome,
    pub(super) neofetch: Option<NeofetchRatio>,
}

#[derive(Debug, PartialEq, Serialize)]
pub(super) struct NeofetchRatio {
    pub(super) tool: String,
    pub(super) median_ms: f64,
    pub(super) speedup: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Outcome {
    Pass,
    Warn,
    Fail,
    Skipped,
    Info,
}

impl Outcome {
    pub(super) fn label(self) -> &'static str {
        match self {
            Outcome::Pass => "PASS",
            Outcome::Warn => "WARN",
            Outcome::Fail => "FAIL",
            Outcome::Skipped => "SKIPPED",
            Outcome::Info => "INFO",
        }
    }
}

pub(super) fn evaluate_budget(summaries: &[ToolSummary]) -> Result<BudgetVerdict, String> {
    let median_ms = |name: &str| {
        summaries
            .iter()
            .find(|summary| summary.name == name)
            .map(|summary| summary.median_ms)
    };
    let purr_median_ms =
        median_ms("purr").ok_or_else(|| "hyperfine results contain no purr entry".to_string())?;
    let fastfetch_median_ms = median_ms("fastfetch");
    let beats_fastfetch = match fastfetch_median_ms {
        Some(fastfetch) if purr_median_ms < fastfetch => Outcome::Pass,
        Some(_) => Outcome::Fail,
        None => Outcome::Skipped,
    };
    let within_soft_budget = if purr_median_ms <= SOFT_BUDGET_MS {
        Outcome::Pass
    } else {
        Outcome::Warn
    };
    let neofetch = ["neofetch", "neowofetch"].into_iter().find_map(|tool| {
        let median_ms = median_ms(tool)?;
        Some(NeofetchRatio {
            tool: tool.to_owned(),
            median_ms,
            speedup: median_ms / purr_median_ms,
        })
    });

    Ok(BudgetVerdict {
        purr_median_ms,
        fastfetch_median_ms,
        beats_fastfetch,
        soft_budget_ms: SOFT_BUDGET_MS,
        within_soft_budget,
        neofetch,
    })
}

pub(super) fn print_verdict(verdict: &BudgetVerdict) {
    let colour = |outcome: Outcome| match outcome {
        Outcome::Pass => outcome.label().green(),
        Outcome::Warn | Outcome::Skipped => outcome.label().yellow(),
        Outcome::Info => outcome.label().cyan(),
        Outcome::Fail => outcome.label().red(),
    };
    println!("\nBudget verdict (report only; never fails the run):");
    for line in verdict_lines(verdict) {
        println!("  [{}] {}", colour(line.0), line.1);
    }
}

pub(super) fn verdict_lines(verdict: &BudgetVerdict) -> Vec<(Outcome, String)> {
    let hard = match verdict.fastfetch_median_ms {
        Some(fastfetch) => format!(
            "HARD: purr median {:.1} ms vs fastfetch median {fastfetch:.1} ms",
            verdict.purr_median_ms
        ),
        None => "HARD: purr vs fastfetch (fastfetch unavailable)".to_string(),
    };
    let soft = format!(
        "SOFT: purr median {:.1} ms <= {:.0} ms",
        verdict.purr_median_ms, verdict.soft_budget_ms
    );
    let mut lines = vec![
        (verdict.beats_fastfetch, hard),
        (verdict.within_soft_budget, soft),
    ];
    match &verdict.neofetch {
        Some(ratio) => lines.push((
            Outcome::Info,
            format!(
                "purr is {:.0}x faster than {} ({:.1} ms)",
                ratio.speedup, ratio.tool, ratio.median_ms
            ),
        )),
        None => lines.push((
            Outcome::Skipped,
            "neofetch/neowofetch unavailable".to_string(),
        )),
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{measurements, summary};

    #[test]
    fn passes_budgets_when_purr_beats_fastfetch_within_soft_budget() {
        let verdict = measurements().verdict;

        assert_eq!(verdict.beats_fastfetch, Outcome::Pass);
        assert_eq!(verdict.within_soft_budget, Outcome::Pass);
        let neofetch = verdict.neofetch.unwrap();
        assert_eq!(neofetch.tool, "neowofetch");
        assert_eq!(neofetch.speedup, 50.0);
    }

    #[test]
    fn fails_hard_budget_and_warns_soft_budget_when_slower() {
        let verdict =
            evaluate_budget(&[summary("purr", 30.0), summary("fastfetch", 30.0)]).unwrap();

        assert_eq!(verdict.beats_fastfetch, Outcome::Fail);
        assert_eq!(verdict.within_soft_budget, Outcome::Warn);
        assert_eq!(verdict.neofetch, None);
    }

    #[test]
    fn skips_hard_budget_without_fastfetch_and_prefers_neofetch() {
        let verdict = evaluate_budget(&[
            summary("purr", 10.0),
            summary("neofetch", 500.0),
            summary("neowofetch", 900.0),
        ])
        .unwrap();

        assert_eq!(verdict.beats_fastfetch, Outcome::Skipped);
        assert_eq!(verdict.neofetch.unwrap().tool, "neofetch");
        assert!(evaluate_budget(&[summary("fastfetch", 1.0)]).is_err());
    }
}
