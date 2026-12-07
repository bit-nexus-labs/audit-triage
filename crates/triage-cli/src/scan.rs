use anchor_lint::{collect_rs_files, lint_source_with_context, Context, Rule};
use anyhow::{bail, Context as _, Result};
use std::cmp::Reverse;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use triage_core::{score_finding, Priority, Scored};

pub struct Entry {
    /// Path relative to the scanned root (the file name if the root is a file).
    pub file: PathBuf,
    pub line: usize,
    pub rule: Rule,
    pub context: Context,
    pub snippet: String,
    pub scored: Scored,
}

pub struct Outcome {
    pub entries: Vec<Entry>,
    /// Files that could not be read or parsed. The other files are still scanned.
    pub problems: Vec<String>,
}

impl Outcome {
    pub fn count(&self, p: Priority) -> usize {
        self.entries
            .iter()
            .filter(|e| e.scored.priority == p)
            .count()
    }

    /// 0 ok, 1 at least one High finding, 2 a file could not be processed (SPEC 3.4).
    pub fn exit_code(&self) -> i32 {
        if !self.problems.is_empty() {
            2
        } else if self.count(Priority::High) > 0 {
            1
        } else {
            0
        }
    }
}

pub fn scan(root: &Path) -> Result<Outcome> {
    if !root.exists() {
        bail!("{}: no such path", root.display());
    }
    let mut files = Vec::new();
    collect_rs_files(root, &mut files)
        .with_context(|| format!("{}: cannot list files", root.display()))?;
    files.sort();

    let mut out = Outcome {
        entries: Vec::new(),
        problems: Vec::new(),
    };
    for f in &files {
        let rel = if root.is_file() {
            PathBuf::from(f.file_name().unwrap_or_default())
        } else {
            f.strip_prefix(root).unwrap_or(f).to_path_buf()
        };
        let src = match fs::read_to_string(f) {
            Ok(s) => s,
            Err(e) => {
                out.problems
                    .push(format!("{}: read error: {e}", rel.display()));
                continue;
            }
        };
        match lint_source_with_context(&src) {
            Err(e) => out
                .problems
                .push(format!("{}: parse error: {e}", rel.display())),
            Ok(found) => {
                let lines: Vec<&str> = src.lines().collect();
                for l in found {
                    let snippet = lines
                        .get(l.line.saturating_sub(1))
                        .unwrap_or(&"")
                        .trim()
                        .to_string();
                    let scored = score_finding(l.rule, &l.context);
                    out.entries.push(Entry {
                        file: rel.clone(),
                        line: l.line,
                        rule: l.rule,
                        context: l.context,
                        snippet,
                        scored,
                    });
                }
            }
        }
    }
    out.entries.sort_by(|a, b| {
        (Reverse(a.scored.score), &a.file, a.line).cmp(&(Reverse(b.scored.score), &b.file, b.line))
    });
    Ok(out)
}

/// Plain text, deterministic: the same input gives the same bytes.
pub fn render(o: &Outcome) -> String {
    let mut s = String::new();
    for e in &o.entries {
        let place = e
            .context
            .fn_name
            .as_ref()
            .map(|n| format!(" in `{n}`"))
            .unwrap_or_default();
        let _ = writeln!(
            s,
            "{}:{}  {} ({})  [{}] {}{}",
            e.file.display(),
            e.line,
            e.scored.priority.label(),
            e.scored.score,
            e.rule.id(),
            e.rule.message(),
            place
        );
        let _ = writeln!(s, "    {}", e.snippet);
        let parts: Vec<String> = e
            .scored
            .reasons
            .iter()
            .map(|r| format!("{} ({})", r.points, r.label))
            .collect();
        let _ = writeln!(s, "    score {} = {}", e.scored.score, parts.join(" + "));
    }
    let _ = writeln!(
        s,
        "{} finding(s): {} High, {} Medium, {} Low",
        o.entries.len(),
        o.count(Priority::High),
        o.count(Priority::Medium),
        o.count(Priority::Low)
    );
    s
}
