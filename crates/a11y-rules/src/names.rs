//! Namensregeln nach WAI-ARIA 1.2, accname 1.2, HTML-AAM und WCAG 2.5.3.
//!
//! Portiert aus auditmysite (`aria_naming_rules`, `dialog_rules`,
//! `summary_name`, `status_messages`, `label_in_name`, `accessible_name`;
//! casoon/barrierlab#15). Norm ist die Spezifikation, auditmysite der
//! Vergleichspunkt — Abweichungen stehen an der jeweiligen Stelle und im
//! CHANGELOG.
//!
//! Kennungen: Elementfamilien mit eigener Namensregel heißen
//! `<familie>/name-missing` wie schon `links/`, `buttons/`, `svg/` und
//! `tables/`; hier kommen `dialog/` und `summary/` dazu. Ein Element mit
//! `role="img"` meldet `images/role-img-name-missing` (1.1.1) neben den
//! übrigen Bildregeln, `meter` und `progressbar` melden
//! `names/indicator-name-missing` (1.1.1). Alle übrigen Rollen, für die ARIA
//! einen Namen verlangt, laufen unter `names/required-missing` (4.1.2) — die
//! Rolle steht in der Meldung, nicht in der Kennung.

use a11y_dom::{
    NameSource, Node, NodeId, NodeKind, ScopedId, Semantics, ancestors, descendants, elements,
    scoped_id,
};
use a11y_report::{Finding, Location, Severity};

use crate::locale::{Locale, pick, tr};
use crate::semantics::named;

fn at(id: NodeId) -> Location {
    Location::node(id.to_string())
}

// --- names/required-missing -----------------------------------------------

/// Rollen mit „Accessible Name Required: True" in WAI-ARIA 1.2, soweit
/// auditmysite sie prüfte. Ohne `button` (`buttons/name-missing`) und
/// `dialog`/`alertdialog` (`dialog/name-missing`).
///
/// Dazu `tab`: ARIA 1.2 führt für ihn kein „Name Required", aber ein Tab ist
/// ein Bedienelement, und WCAG 4.1.2 verlangt für jedes einen bestimmbaren
/// Namen. auditmysite meldete den leeren Tab (`aria-label`); ohne ihn ginge
/// der Fall verloren.
///
/// Ohne `img`: Elemente, die erst durch `role="img"` zum Bild werden, meldet
/// `images/role-img-name-missing` unter 1.1.1 (ACT 23a2a8). Ohne `meter` und
/// `progressbar`: Anzeigen, keine Bedienelemente; sie meldet
/// `names/indicator-name-missing` unter 1.1.1.
///
/// Nicht übernommen: `menu` — ein Container, kein Bedienelement; ARIA 1.2
/// verlangt keinen Namen. Die weiteren Pflichtrollen der Spezifikation
/// (`region`, `table`, `grid`, `tree`, …) haben eigene Regeln oder
/// keinen Beleg im Korpus.
const NAME_REQUIRED: &[&str] = &[
    "checkbox",
    "combobox",
    "grid",
    "link",
    "listbox",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "option",
    "radio",
    "radiogroup",
    "searchbox",
    "slider",
    "spinbutton",
    "switch",
    "tab",
    "textbox",
    "tree",
    "treegrid",
    "treeitem",
];

/// Ob ein natives Formularfeld überhaupt eine Beschriftung behauptet — dieselbe
/// Prüfung wie `forms/label-missing`. Fehlt sie, meldet jene Regel das Feld;
/// hier bleibt der Fall, dass die Beschriftung da ist, aber leer ausgeht.
fn label_claims<'a, N: Node<'a>>(n: N, label_for: &[ScopedId]) -> bool {
    n.attr("aria-label").is_some_and(|v| !v.trim().is_empty())
        || n.has_attr("aria-labelledby")
        || n.attr("id")
            .is_some_and(|id| label_for.contains(&scoped_id(n, id)))
        || ancestors(n).any(|a| a.is_element("label"))
        || n.attr("title").is_some_and(|v| !v.trim().is_empty())
}

pub(crate) fn required_names<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    let label_for: Vec<ScopedId> = elements(doc)
        .filter(|n| n.is_element("label"))
        .filter_map(|n| n.attr("for").map(|f| scoped_id(n, f)))
        .collect();

    for n in elements(doc) {
        if doc.is_ignored(n) {
            continue;
        }
        let Some(role) = doc.role(n) else { continue };
        if !NAME_REQUIRED.contains(&role.as_str()) {
            continue;
        }
        // Schon von einer eigenen Regel erfasst: `a[href]` von
        // `links/name-missing`.
        if n.is_element("a") && n.has_attr("href") {
            continue;
        }
        // Die Optionen eines `<select>` stellt Chrome nicht als `option` aus,
        // und die leere Platzhalteroption ist gängig und harmlos.
        if n.is_element("option") {
            continue;
        }
        if matches!(n.local_name(), "input" | "select" | "textarea") && !label_claims(n, &label_for)
        {
            continue;
        }
        if named(doc, n) {
            continue;
        }
        // Ein Formularfeld ohne Namen wiegt wie das native Feld ohne Label
        // (`forms/label-missing`, Critical) — die ARIA-Rolle macht es nicht
        // leichter. auditmysite meldete beide Fälle als Critical (3.3.2);
        // die übrigen Rollen bleiben High.
        let severity = if matches!(
            role.as_str(),
            "textbox"
                | "searchbox"
                | "combobox"
                | "listbox"
                | "spinbutton"
                | "slider"
                | "checkbox"
                | "radio"
                | "radiogroup"
                | "switch"
        ) {
            Severity::Critical
        } else {
            Severity::High
        };
        out.push(
            Finding::fail(
                "names/required-missing",
                tr!(
                    locale,
                    "The element with role \"{role}\" has no accessible name.",
                    "Das Element mit der Rolle \"{role}\" hat keinen zugänglichen Namen.",
                ),
            )
            .with_severity(severity)
            .with_wcag(["4.1.2"])
            .at(at(n.id())),
        );
    }
}

// --- names/indicator-name-missing -----------------------------------------

/// 1.1.1: Eine Anzeige mit der Rolle `meter` oder `progressbar` (nativ
/// `<meter>`, `<progress>` oder per ARIA) ohne zugänglichen Namen.
///
/// WAI-ARIA 1.2 verlangt für beide Rollen einen Namen („Accessible Name
/// Required"). Bedienbar sind sie nicht, also keine Bedienelemente im Sinn
/// von 4.1.2, sondern grafische Darstellung eines Werts: Nicht-Text-Inhalt
/// (1.1.1), dessen Textalternative sagen muss, was gemessen wird. axe ordnet
/// `aria-meter-name` und `aria-progressbar-name` ebenso 1.1.1 zu. Eine
/// ACT-Regel gibt es dafür nicht.
pub(crate) fn indicator_names<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        if doc.is_ignored(n) {
            continue;
        }
        let Some(role) = doc.role(n) else { continue };
        if !matches!(role.as_str(), "meter" | "progressbar") {
            continue;
        }
        if named(doc, n) {
            continue;
        }
        out.push(
            Finding::fail(
                "names/indicator-name-missing",
                tr!(
                    locale,
                    "The element with role \"{role}\" has no accessible name.",
                    "Das Element mit der Rolle \"{role}\" hat keinen zugänglichen Namen.",
                ),
            )
            .with_severity(Severity::High)
            .with_wcag(["1.1.1"])
            .at(at(n.id())),
        );
    }
}

// --- images/role-img-name-missing -----------------------------------------

/// 1.1.1: Ein Element, das erst durch `role="img"` zum Bild wird (`<div>`,
/// `<span>`, `<canvas>`, …), ohne zugänglichen Namen. WAI-ARIA 1.2 verlangt
/// für `img` einen Namen, und ACT 23a2a8 ordnet den Fall allein 1.1.1 zu —
/// darum eine eigene Kennung statt `names/required-missing` (4.1.2).
///
/// `<img>` meldet `images/alt-missing`, SVG `svg/name-missing`. `image` ist
/// die Rolle, unter der Chrome ein Bild ausstellt (WAI-ARIA 1.3 führt sie als
/// Synonym von `img`); ein Host mit Chrome-Rollen meldet sie so.
pub(crate) fn role_img_names<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        if doc.is_ignored(n) {
            continue;
        }
        let Some(role) = doc.role(n) else { continue };
        if !matches!(role.as_str(), "img" | "image") {
            continue;
        }
        if n.is_element("img") || a11y_dom::in_svg(n) {
            continue;
        }
        if named(doc, n) {
            continue;
        }
        out.push(
            Finding::fail(
                "images/role-img-name-missing",
                tr!(
                    locale,
                    "The element with role \"{role}\" has no accessible name.",
                    "Das Element mit der Rolle \"{role}\" hat keinen zugänglichen Namen.",
                ),
            )
            .with_severity(Severity::High)
            .with_wcag(["1.1.1"])
            .at(at(n.id())),
        );
    }
}

// --- names/symbol-only ----------------------------------------------------

/// Die interaktiven Rollen aus auditmysite `accessible_name`.
const INTERACTIVE: &[&str] = &[
    "button",
    "link",
    "textbox",
    "checkbox",
    "radio",
    "combobox",
    "listbox",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "option",
    "tab",
    "treeitem",
    "slider",
    "spinbutton",
    "searchbox",
    "switch",
];

/// Ob der Name aus einem Autorenattribut stammt (`aria-label`,
/// `aria-labelledby`, `title`). Mit `name_source` vom Host sicher, ohne es aus
/// den Attributen erschlossen: `aria-labelledby` und `aria-label` schlagen den
/// Inhalt, `title` zählt nur, wenn er den Namen wörtlich stellt.
fn name_from_attribute<'n, D: Semantics>(doc: &'n D, n: D::N<'n>, name: &str) -> bool {
    match doc.name_source(n) {
        Some(q) => matches!(
            q,
            NameSource::AriaLabel | NameSource::AriaLabelledBy | NameSource::Title
        ),
        None => {
            n.attr("aria-labelledby")
                .is_some_and(|v| !v.trim().is_empty())
                || n.attr("aria-label").is_some_and(|v| !v.trim().is_empty())
                || n.attr("title").is_some_and(|v| v.trim() == name.trim())
        }
    }
}

/// Ein Name aus einem einzigen Zeichen, das weder Buchstabe noch Ziffer ist —
/// „×", „☰", „→". Ein Screenreader liest daraus „mal" oder nichts.
///
/// `REVIEW` statt auditmysites Verstoß: 4.1.2 verlangt einen Namen, über
/// seine Güte sagt es nichts. Buchstaben zählen nach Unicode, nicht nur ASCII
/// („Ä" ist kein Symbol).
pub(crate) fn symbol_names<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        if doc.is_ignored(n) {
            continue;
        }
        let Some(role) = doc.role(n) else { continue };
        if !INTERACTIVE.contains(&role.as_str()) {
            continue;
        }
        let Some(name) = doc.accessible_name(n) else {
            continue;
        };
        let mut character = name.trim().chars();
        let (Some(z), None) = (character.next(), character.next()) else {
            continue;
        };
        if z.is_alphanumeric() || !name_from_attribute(doc, n, &name) {
            continue;
        }
        out.push(
            Finding::review(
                "names/symbol-only",
                tr!(
                    locale,
                    "The accessible name \"{z}\" is only a symbol.",
                    "Der zugängliche Name \"{z}\" ist nur ein Symbol.",
                ),
            )
            .with_severity(Severity::Medium)
            .with_wcag(["4.1.2"])
            .at(at(n.id())),
        );
    }
}

// --- names/description-duplicates-name ---------------------------------------

/// Eine Beschreibung, die den Namen nur wiederholt, ist überflüssig; 4.1.2
/// verlangt nicht, dass beide verschieden sind. Darum `REVIEW`, kein Verstoß
/// (Entscheidung zu casoon/auditmysite#919). Verglichen wird ohne Groß- und
/// Kleinschreibung, Satzzeichen und Leerraum.
pub(crate) fn description_duplicates_name<D: Semantics>(
    doc: &D,
    locale: Locale,
    out: &mut Vec<Finding>,
) {
    for n in elements(doc) {
        if doc.is_ignored(n) {
            continue;
        }
        let Some(role) = doc.role(n) else { continue };
        if !INTERACTIVE.contains(&role.as_str()) {
            continue;
        }
        let (Some(name), Some(description)) =
            (doc.accessible_name(n), doc.accessible_description(n))
        else {
            continue;
        };
        let key = normalised(&name);
        if key.is_empty() || key != normalised(&description) {
            continue;
        }
        out.push(
            Finding::review(
                "names/description-duplicates-name",
                tr!(
                    locale,
                    "The accessible description repeats the name \"{name}\".",
                    "Die zugängliche Beschreibung wiederholt den Namen \"{name}\".",
                ),
            )
            .with_severity(Severity::Low)
            .with_wcag(["4.1.2"])
            .at(at(n.id())),
        );
    }
}

// --- dialog/* ---------------------------------------------------------------

/// Ein `<dialog>` ohne `open` ist geschlossen und nicht dargestellt (HTML,
/// „The dialog element"); er steht nicht im Accessibility-Tree.
fn closed<'a, N: Node<'a>>(n: N) -> bool {
    n.is_element("dialog") && !n.has_attr("open")
}

/// Dialoge brauchen einen Namen (WAI-ARIA 1.2, `dialog` und `alertdialog`:
/// „Accessible Name Required"). Ersetzt auditmysite `aria-dialog-name` und
/// `dialog-name`, die denselben Fall doppelt meldeten.
pub(crate) fn dialog_names<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        if doc.is_ignored(n) || closed(n) {
            continue;
        }
        if !matches!(doc.role(n).as_deref(), Some("dialog" | "alertdialog")) {
            continue;
        }
        if !named(doc, n) {
            out.push(
                Finding::fail(
                    "dialog/name-missing",
                    pick!(
                        locale,
                        "The dialog has no accessible name.",
                        "Der Dialog hat keinen zugänglichen Namen.",
                    ),
                )
                .with_severity(Severity::High)
                .with_wcag(["4.1.2"])
                .at(at(n.id())),
            );
        }
    }
}

/// Ein `role="dialog"` ohne `aria-modal="true"`.
///
/// `REVIEW` statt auditmysites Verstoß: ARIA verlangt `aria-modal` nicht, und
/// ein nicht modaler Dialog trägt es zu Recht nicht. Ob der Dialog modal
/// gemeint ist, zeigt erst das Verhalten. Ein natives `<dialog>` bleibt außen
/// vor: Ob es per `showModal()` geöffnet wurde, liefert kein Tier.
pub(crate) fn dialog_modal<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        if doc.is_ignored(n) || n.is_element("dialog") {
            continue;
        }
        if doc.role(n).as_deref() != Some("dialog") {
            continue;
        }
        if n.attr("aria-modal").is_some_and(|v| v.trim() == "true") {
            continue;
        }
        out.push(
            Finding::review(
                "dialog/modal-unmarked",
                pick!(
                    locale,
                    "The dialog is not marked as modal (aria-modal=\"true\").",
                    "Der Dialog ist nicht als modal ausgezeichnet (aria-modal=\"true\").",
                ),
            )
            .with_severity(Severity::Medium)
            .with_wcag(["4.1.2"])
            .at(at(n.id())),
        );
    }
}

// --- summary/name-missing ---------------------------------------------------

/// Die `<summary>`, die ihr `<details>` bedient: das erste `summary`-Kind
/// (HTML, „The details element"). Nur sie ist ein Bedienelement.
fn handles_details<'a, N: Node<'a>>(n: N) -> bool {
    n.is_element("summary")
        && n.parent().is_some_and(|p| {
            p.is_element("details")
                && p.children()
                    .find(|k| k.kind() == NodeKind::Element && k.is_element("summary"))
                    .is_some_and(|first| first == n)
        })
}

/// Der Umschalter eines `<details>` braucht einen Namen. Über das Element
/// erkannt, nicht über die Rolle: `accname` gibt `button`, Chrome
/// `DisclosureTriangle`. auditmysite meldete zusätzlich das `<details>`
/// selbst; dessen Name stammt aber aus der `summary`, das war derselbe Fall
/// zweimal.
pub(crate) fn summary_names<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        if !handles_details(n) || doc.is_ignored(n) {
            continue;
        }
        if !named(doc, n) {
            out.push(
                Finding::fail(
                    "summary/name-missing",
                    pick!(
                        locale,
                        "The summary of the disclosure widget has no accessible name.",
                        "Die Zusammenfassung des Aufklappelements hat keinen zugänglichen Namen.",
                    ),
                )
                .with_severity(Severity::High)
                .with_wcag(["4.1.2"])
                .at(at(n.id())),
            );
        }
    }
}

// --- status/live-overridden -------------------------------------------------

/// Eine Live-Region, deren `aria-live` die Vorgabe ihrer Rolle umstellt
/// (WAI-ARIA 1.2: `alert` assertive, `status` und `log` polite).
///
/// `off` stellt die Ansage ab — „updates to the region should not be
/// presented" —, das ist ein Verstoß gegen 4.1.3. Eine andere Dringlichkeit
/// dagegen wird weiter angesagt, nur früher oder später; ARIA erlaubt das
/// Überschreiben. Deshalb dort `REVIEW` statt auditmysites Verstoß.
/// Schweregrade wie in auditmysite: `alert` hoch, `status` und `log` mittel.
pub(crate) fn live_regions<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        if doc.is_ignored(n) {
            continue;
        }
        let Some(live) = n.attr("aria-live") else {
            continue;
        };
        let live = live.trim().to_ascii_lowercase();
        let Some(role) = doc.role(n) else { continue };
        let (default, severity) = match role.as_str() {
            "alert" => ("assertive", Severity::High),
            "status" => ("polite", Severity::Medium),
            "log" => ("polite", Severity::Medium),
            _ => continue,
        };
        let finding = match live.as_str() {
            "off" => Finding::fail(
                "status/live-overridden",
                tr!(
                    locale,
                    "role=\"{role}\" has aria-live=\"off\": its updates are not announced.",
                    "role=\"{role}\" hat aria-live=\"off\": Änderungen werden nicht angesagt.",
                ),
            ),
            // Die Dringlichkeit von `log` umzustellen bemängelte auditmysite
            // nicht.
            "polite" | "assertive" if live != default && role != "log" => Finding::review(
                "status/live-overridden",
                tr!(
                    locale,
                    "role=\"{role}\" has aria-live=\"{live}\" instead of its default \"{default}\".",
                    "role=\"{role}\" hat aria-live=\"{live}\" statt der Vorgabe \"{default}\".",
                ),
            ),
            _ => continue,
        };
        out.push(
            finding
                .with_severity(severity)
                .with_wcag(["4.1.3"])
                .at(at(n.id())),
        );
    }
}

// --- label-in-name/mismatch -------------------------------------------------

/// Rollen, deren sichtbare Beschriftung ihr Inhalt ist (WAI-ARIA 1.2, „Name
/// From: contents"). auditmysite prüfte nur `button`.
const NAME_FROM_CONTENT: &[&str] = &[
    "button",
    "checkbox",
    "link",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "option",
    "radio",
    "switch",
    "tab",
    "treeitem",
];

/// Wie `str::to_lowercase`, auch beim griechischen Σ am Wortende („ΟΔΟΣ" →
/// „οδος"). Die Standardfunktion bringt dafür eigene Unicode-Tabellen in
/// `a11y-wasm`; hier entscheiden die Nachbarbuchstaben.
pub(crate) fn lower(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_word = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == 'Σ' && in_word && !chars.peek().is_some_and(|n| n.is_alphabetic()) {
            out.push('ς');
        } else {
            out.extend(c.to_lowercase());
        }
        in_word = c.is_alphabetic();
    }
    out
}

/// Kleinbuchstaben, Buchstaben und Ziffern nach Unicode, alles andere fällt
/// weg — auch die Leerzeichen. So stört weder Satzzeichen noch die fehlende
/// Trennung zwischen Blockelementen („A.B" statt „A. B", auditmysite#513).
fn normalised(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Ob `label` (schon [`normalised`]) im Namen steht und dort an Wortgrenzen
/// beginnt und endet: „Français" steht nicht in „version française" (ACT
/// 2ee8b8: „works on full words"). Eine Grenze liegt, wo im Namen ein anderes
/// Zeichen dazwischenstand. Ab U+0E00 folgen Schriften ohne Wortzwischenraum
/// (Thai, Chinesisch, Japanisch); dort gilt jede Stelle als Grenze.
fn contains_words(name: &str, label: &str) -> bool {
    let mut text = String::new();
    let mut bounds = Vec::new();
    let mut before: Option<char> = None;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            before = None;
            continue;
        }
        if before.is_none_or(|b| b >= '\u{E00}' || c >= '\u{E00}') {
            bounds.push(text.len());
        }
        text.extend(c.to_lowercase());
        before = Some(c);
    }
    bounds.push(text.len());
    bounds
        .iter()
        .any(|b| text[*b..].starts_with(label) && bounds.binary_search(&(b + label.len())).is_ok())
}

/// Ob der Name vom Autor statt aus dem Inhalt kommt.
fn name_from_the_author<'n, D: Semantics>(doc: &'n D, n: D::N<'n>) -> bool {
    match doc.name_source(n) {
        Some(q) => matches!(q, NameSource::AriaLabel | NameSource::AriaLabelledBy),
        None => {
            n.attr("aria-labelledby")
                .is_some_and(|v| !v.trim().is_empty())
                || n.attr("aria-label").is_some_and(|v| !v.trim().is_empty())
        }
    }
}

/// Der sichtbare Text eines Elements: aller dargestellte Text darunter, auch
/// unter `aria-hidden` — verborgen vor der Assistenztechnik ist nicht
/// unsichtbar. Visuell versteckter Text (`.sr-only`) fällt weg, wenn der Host
/// ihn meldet (`Rendering::visually_hidden`, siehe `visibility.rs`); ohne
/// Stile ist er nicht zu erkennen und zählt mit.
fn visible_text<'a, N: Node<'a>>(n: N) -> String {
    descendants(n)
        .filter(|k| k.kind() == NodeKind::Text)
        .map(|k| k.text())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Ab diesem Verhältnis von sichtbarem Text zu Name ist das Element
/// vermutlich ein zusammengesetztes Widget (Karte mit Vorder- und Rückseite),
/// dessen knapper Name bewusst gewählt ist (auditmysite#513).
const COMPOSED: usize = 2;

/// WCAG 2.5.3: Der Name enthält den sichtbaren Text. Wer per Sprache „Senden"
/// sagt, trifft den Button mit `aria-label="Formular abschicken"` nicht.
///
/// Verglichen wird ohne Groß-/Kleinschreibung, Satzzeichen und Leerraum, aber
/// nur an Wortgrenzen des Namens ([`contains_words`]).
/// Kein Befund, wenn der sichtbare Text nur aus Symbolen besteht (Icons nimmt
/// das Understanding-Dokument aus) oder wenn umgekehrt der Name im sichtbaren
/// Text steht (wie auditmysite). Ist der sichtbare Text mehr als doppelt so
/// lang wie der Name, `REVIEW` statt Verstoß.
pub(crate) fn label_in_name<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        // Die Regel sieht Dargestelltes, auch unter `aria-hidden`; ein Element
        // dort hat aber keinen Namen, den jemand spräche.
        if doc.is_ignored(n)
            || n.attr("aria-hidden") == Some("true")
            || ancestors(n).any(|a| a.attr("aria-hidden") == Some("true"))
        {
            continue;
        }
        let Some(role) = doc.role(n) else { continue };
        if !NAME_FROM_CONTENT.contains(&role.as_str()) || !name_from_the_author(doc, n) {
            continue;
        }
        let Some(name) = doc.accessible_name(n) else {
            continue;
        };
        let visible = visible_text(n);
        // Ein sichtbares Label ohne Buchstaben ist ein Symbol (`¹⁾`, `×`,
        // `→`); 2.5.3 nimmt Symbole ausdrücklich aus (Understanding 2.5.3,
        // „symbolic text characters"). Beleg: dm.de, Fußnote „¹⁾" mit dem
        // Namen „Zur Fußnote 1".
        if !visible.chars().any(char::is_alphabetic) {
            continue;
        }
        // Ein einzelnes Zeichen steht ebenso für ein Symbol — das „X" zum
        // Schließen (ACT 2ee8b8: „characters expressing non-text content").
        if normalised(&visible).chars().count() == 1 {
            continue;
        }
        let (s, m) = (normalised(&visible), normalised(&name));
        // Nur wenn der Name das Sichtbare enthält, ist 2.5.3 erfüllt. Ist der
        // Name bloß ein Teil davon („Pricing" zu „Pricing plans"), fehlt
        // ein Teil der Beschriftung im Namen (Understanding 2.5.3).
        if s.is_empty() || m.is_empty() || contains_words(&name, &s) {
            continue;
        }
        // Zeichen für Zeichen enthalten, aber nur als Teil eines längeren
        // Wortes: Der Wortlaut von 2.5.3 verlangt nur, dass der Name den Text
        // enthält; ACT 2ee8b8 (Vorschlag) verlangt ganze Wörter. Kein sicherer
        // Verstoß, also `REVIEW`.
        let inside_a_word = m.contains(&s);
        // Stehen alle Wörter des Sichtbaren im Namen, nur in anderer
        // Reihenfolge, spricht die Spracheingabe sie trotzdem — ein Hinweis,
        // kein Verstoß. Beleg: dm.de, Karten-Link mit Titel und Teaser in
        // umgekehrter Folge.
        let words = |t: &str| -> Vec<String> {
            t.split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .map(lower)
                .collect()
        };
        let in_names = words(&name);
        let rearranged = words(&visible).iter().all(|w| in_names.contains(w));
        let (name, visible) = (
            name.trim(),
            visible.split_whitespace().collect::<Vec<_>>().join(" "),
        );
        let text = if inside_a_word {
            tr!(
                locale,
                "The accessible name \"{name}\" contains the visible label \"{visible}\" only as \
                 part of a longer word.",
                "Der zugängliche Name \"{name}\" enthält die sichtbare Beschriftung \"{visible}\" \
                 nur als Teil eines längeren Wortes.",
            )
        } else {
            tr!(
                locale,
                "The accessible name \"{name}\" does not contain the visible label \"{visible}\".",
                "Der zugängliche Name \"{name}\" enthält die sichtbare Beschriftung \"{visible}\" nicht.",
            )
        };
        let f = if inside_a_word || rearranged || s.chars().count() > m.chars().count() * COMPOSED {
            Finding::review("label-in-name/mismatch", text)
        } else {
            Finding::fail("label-in-name/mismatch", text)
        };
        out.push(
            f.with_severity(Severity::Medium)
                .with_wcag(["2.5.3"])
                .at(at(n.id())),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::lower;

    #[test]
    fn lower_matches_the_standard_library() {
        for s in [
            "Weiter zum INHALT",
            "ÄÖÜ ß ẞ",
            "İstanbul",
            "ΟΔΟΣ ΣΟΦΟΣ, ΟΡΟΣ",
            "Σ",
            "ΑΣ1 Σας",
            "МЕНЮ",
            "日本語 ABC",
            "",
        ] {
            assert_eq!(lower(s), s.to_lowercase(), "{s}");
        }
    }
}
