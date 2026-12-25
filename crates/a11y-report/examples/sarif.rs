//! A report as SARIF 2.1.0, printed to standard output.
//!
//! `cargo run -p a11y-report --features sarif --example sarif`

use a11y_report::sarif::{ColumnKind, SarifBuilder};
use a11y_report::{Finding, Location, NotRun, Report, RuleRun, Severity, SourcePosition};

fn main() {
    let mut report = Report::new();
    report.push(
        Finding::fail("images/alt-missing", "The image has no alt attribute.")
            .with_severity(Severity::High)
            .with_help_url("https://www.w3.org/WAI/tutorials/images/")
            .at(Location::file("about/index.html")
                .with_selector("main > img")
                .with_position(SourcePosition::new(12, 5, 210))
                .with_end(SourcePosition::new(12, 27, 232))),
    );
    report.record(
        RuleRun::not_run("contrast/text", NotRun::CapabilityMissing)
            .with_reason("static analysis has no rendering values"),
    );

    let mut sarif = SarifBuilder::new("my-tool")
        .version("1.0.0")
        .column_kind(ColumnKind::UnicodeCodePoints)
        .fingerprint("myTool/v1");
    sarif.report(&report.finish());
    println!("{:#}", sarif.build());
}
