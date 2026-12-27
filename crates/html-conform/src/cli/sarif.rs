//! SARIF 2.1.0 for GitHub Code Scanning, built by `a11y_report::sarif`.
//!
//! Only findings that were decided become `results` (`Fail` is `error`,
//! `Review` is `warning`). An `Untested` finding, a content class that was
//! not checked, and a file that could not be checked are never results: they
//! are `toolExecutionNotifications` of the single invocation.
//!
//! `partialFingerprints["htmlConform/v1"]` is `<hash>:<n>`: `<hash>` is the
//! 64-bit FNV-1a of `rule id NUL normalised path NUL message` in 16 hex
//! digits, `<n>` counts, in position order, the findings of the same file that
//! share rule and message. Line numbers are left out on purpose, so
//! the fingerprint survives edits above a finding.

use std::collections::HashMap;

use a11y_report::Location;
use a11y_report::sarif::{ColumnKind, Level, Notification, RuleMetadata, SarifBuilder};

use crate::input::{FileResult, STDIN_NAME};
use crate::output::{findings, not_checked_reason, notes};

const HELP_URI: &str = "https://casoon.github.io/barrierlab/docs/html-conform/guides/rule-ids/";

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &b| {
        (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

pub fn fingerprint(rule_id: &str, path: &str, message: &str, occurrence: usize) -> String {
    let key = format!("{rule_id}\0{path}\0{message}");
    format!("{:016x}:{occurrence}", fnv1a(key.as_bytes()))
}

pub fn render(results: &[FileResult]) -> String {
    // Loaded on the first rule. Findings exist only if the embedded rule files
    // loaded for the check, so the catalogue cannot fail then.
    let mut catalogue = None;
    let mut seen: HashMap<(String, String, String), usize> = HashMap::new();
    let mut sarif = SarifBuilder::new("html-conform")
        .version(env!("CARGO_PKG_VERSION"))
        .information_uri("https://github.com/casoon/barrierlab")
        // Columns count Unicode scalar values (`SourceLocation`).
        .column_kind(ColumnKind::UnicodeCodePoints)
        .without_logical_locations()
        .rules(move |finding| {
            let catalogue = catalogue.get_or_insert_with(|| {
                html_conform::rules()
                    .expect("the rule files loaded for the check that produced findings")
            });
            let description = catalogue
                .iter()
                .find(|rule| rule.id == finding.rule_id)
                .map_or_else(
                    || "html-conform finding".to_owned(),
                    |rule| rule.description.clone(),
                );
            RuleMetadata::new()
                .with_short_description(description)
                .with_help_uri(HELP_URI)
        })
        .fingerprint_with("htmlConform/v1", move |finding| {
            let path = finding.location.file.clone().unwrap_or_default();
            let count = seen
                .entry((
                    path.clone(),
                    finding.rule_id.clone(),
                    finding.message.clone(),
                ))
                .or_default();
            *count += 1;
            fingerprint(&finding.rule_id, &path, &finding.message, *count)
        });

    for result in results {
        for finding in findings(result) {
            sarif.finding(finding);
        }
        if let Some(reason) = not_checked_reason(result) {
            let mut notification = Notification::new(
                Level::Error,
                "not-checked",
                format!("not checked: {reason}"),
            );
            if result.path != STDIN_NAME {
                notification = notification.at(Location::file(&result.path));
            }
            sarif.notification(notification);
        }
        for note in notes(result) {
            sarif.notification(
                Notification::new(
                    Level::Note,
                    note.class,
                    format!("not fully checked: {}", note.detail),
                )
                .at(Location::file(&result.path)),
            );
        }
    }

    format!("{:#}\n", sarif.build())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_is_stable() {
        // Pinned: changing the derivation re-opens every alert downstream.
        let expected = format!("{:016x}:2", fnv1a(b"a\0b.html\0m"));
        assert_eq!(fingerprint("a", "b.html", "m", 2), expected);
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
    }
}
