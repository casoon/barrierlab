//! Das gemeinsame Konformitäts-Korpus: was eine Regel auf einer Seite melden soll.
//!
//! Die Dateien liegen in `corpus/` im Wurzelverzeichnis des Workspaces und sind
//! hier eingebettet, damit Rust-Hosts keine Pfade brauchen. Das Format ist an
//! genau einer Stelle festgelegt: ändert sich ein Feld, scheitert der Bau des
//! Hosts, nicht erst ein Testlauf.
//!
//! Ein Fall besteht aus `<name>.html` und `<name>.expected.json`. Regelkennungen
//! sind die aus `a11y-rules`; Fälle mit hostspezifischen Kennungen bleiben beim
//! Host.

#![forbid(unsafe_code)]

use include_dir::{Dir, include_dir};
use serde::Deserialize;

static CORPUS: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../../corpus");

/// Was die Prüfung zu einem Element oder einer Seite ergeben soll.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Bestätigter Verstoß.
    Violation,
    /// Geprüft und bestanden.
    Pass,
    /// Prüfhinweis: der Host kann nicht entscheiden.
    NeedsReview,
    /// Kein Befund welcher Art auch immer, auch kein Prüfhinweis.
    Absent,
    /// Die Seite enthält nichts, worauf die Regel zutrifft; sie muss trotzdem
    /// laufen und nichts melden.
    NotApplicable,
    /// Die Seite stört das Verfahren der Regel: sie gilt als nicht gelaufen und
    /// darf weder bestehen noch melden.
    Errored,
}

/// Eine Erwartung zu einer Regel, optional eingegrenzt auf ein Element.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expectation {
    pub rule_id: String,
    #[serde(default)]
    pub selector: Option<String>,
    pub verdict: Verdict,
    /// Genaue Zahl der Befunde dieser Art (einer je betroffenem Element), damit eine
    /// doppelt gemeldete Regel auffällt.
    #[serde(default)]
    pub occurrences: Option<usize>,
    /// Was ein Host können muss, um das zu bedienen, z. B. `probe:paste`. Ein
    /// Host, dem das fehlt, überspringt die Erwartung.
    #[serde(default)]
    pub requires: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectedFile {
    case: String,
    expectations: Vec<Expectation>,
}

/// Ein Korpusfall: eine Seite und das, was darauf gelten soll.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    pub name: String,
    pub html: &'static str,
    pub expectations: Vec<Expectation>,
}

/// Alle Fälle, nach Name sortiert.
///
/// # Panics
/// Bei einer Datei, die nicht dem Format entspricht oder der das Gegenstück
/// fehlt. Das Korpus ist eingebettet; ein Fehler darin ist ein Fehler dieser
/// Crate, nie einer der Eingabe.
pub fn cases() -> Vec<Case> {
    let mut out: Vec<Case> = CORPUS
        .files()
        .filter_map(|f| {
            let file = f.path().file_name()?.to_str()?;
            let name = file.strip_suffix(".expected.json")?;
            let parsed: ExpectedFile =
                serde_json::from_slice(f.contents()).unwrap_or_else(|e| panic!("{file}: {e}"));
            assert_eq!(parsed.case, name, "{file}: `case` must match the file name");
            let html = CORPUS
                .get_file(format!("{name}.html"))
                .unwrap_or_else(|| panic!("{name}.html fehlt"))
                .contents_utf8()
                .unwrap_or_else(|| panic!("{name}.html ist kein UTF-8"));
            Some(Case {
                name: name.to_owned(),
                html,
                expectations: parsed.expectations,
            })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}
