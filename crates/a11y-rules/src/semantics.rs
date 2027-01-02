//! Tier-2-Regeln: brauchen einen echten Accessible Name.
//!
//! Warum das nicht strukturell geht: Der Accessible Name eines Links oder
//! Buttons entsteht nach einem mehrstufigen Verfahren — `aria-labelledby` löst
//! Verweisketten auf, versteckte Teilbäume zählen unter bestimmten Bedingungen
//! doch mit, `alt` eines eingebetteten Bildes fließt ein. Eine Näherung aus
//! Teilbaumtext plus `aria-label` liegt in genau den Fällen falsch, in denen
//! es darauf ankommt.
//!
//! Hosts ohne [`Semantics`] vermerken diese Regeln als `NotRun::CapabilityMissing` — siehe
//! [`crate::run`].
//!
//! [`Semantics`]: a11y_dom::Semantics

use a11y_dom::{Node, NodeId, Semantics, Tier, descendants, elements, in_svg};
use a11y_report::{Finding, Location, Severity};

use crate::locale::{Locale, de_text, pick, tr};
use crate::names::lower;
use crate::registry::{Meta, SemanticsRule};
use crate::visibility::Scope;

fn at(id: NodeId) -> Location {
    crate::node_loc(id)
}

/// Ob ein Zeichen im Private Use Area liegt. Symbolschriften (Font Awesome,
/// Glyphicons, Icomoon) legen ihre Glyphen dorthin und setzen sie per
/// `content: "\f002"` auf `::before`.
fn private_use(c: char) -> bool {
    matches!(c, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{FFFFD}' | '\u{100000}'..='\u{10FFFD}')
}

/// Ob der Host dem Knoten einen Namen gibt, den jemand lesen oder sprechen
/// kann. Ein Name, der nur aus Leerraum und Private-Use-Zeichen besteht, ist
/// keiner: Chromium rechnet den `::before`-Inhalt eines Icon-Fonts in den Namen
/// ein (`<a href="#"><i class="fa fa-search"></i></a>` heißt dort U+F002),
/// vorgelesen wird aber nichts Verständliches. Beleg: ostseecamp-ferienpark.de,
/// Suchsymbol der Kopfzeile (axe: `link-name`).
///
/// Fällt der Name so weg, geht die Berechnung weiter: accname 1.2 Schritt 2I
/// nimmt das `title`-Attribut als Name, wenn der Inhalt keinen hergibt (axe
/// `link-name` nimmt es ebenfalls). Chromium führt `title` dann nur als
/// Beschreibung, der Name bleibt der Glyph (`<a title="Follow us on
/// LinkedIn"><i class="wxp-icon--linkedin"></i></a>`, basf.com). Ein `title`
/// aus nur Leerraum oder Private-Use-Zeichen zählt nicht.
pub(crate) fn named<'n, D: Semantics>(doc: &'n D, n: D::N<'n>) -> bool {
    let readable = |s: &str| s.chars().any(|c| !c.is_whitespace() && !private_use(c));
    match doc.accessible_name(n) {
        Some(s) if readable(&s) => true,
        Some(s) if s.trim().is_empty() => false,
        Some(_) => n.attr("title").is_some_and(readable),
        None => false,
    }
}

fn link_names<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        if !n.is_element("a") || !n.has_attr("href") || doc.is_ignored(n) {
            continue;
        }
        if !named(doc, n) {
            out.push(
                Finding::fail(
                    "links/name-missing",
                    pick!(
                        locale,
                        "The link has no accessible name.",
                        "Der Link hat keinen zugänglichen Namen.",
                    ),
                )
                .with_severity(Severity::Critical)
                .with_wcag(["2.4.4", "4.1.2"])
                .at(at(n.id())),
            );
        }
    }
}

/// Was die Button-Regel an einem Element feststellt — eine Quelle für die
/// Befunde und für [`crate::evaluate_full`].
pub(crate) enum ButtonName {
    /// Ein Button ohne Namen.
    Missing,
    Named {
        name: String,
        /// Ob die Namenspflicht gilt. Nicht an `<input type="image">` ohne
        /// Button-Rolle; dort zählt nur, ob der Name nichtssagend ist.
        is_button: bool,
        /// Der Name steht in [`GENERIC_BUTTONS`] oder ist ein Bilddateiname.
        generic: bool,
    },
}

/// `None`, wenn die Button-Regel das Element nicht betrachtet.
pub(crate) fn button_name<'n, D: Semantics>(doc: &'n D, n: D::N<'n>) -> Option<ButtonName> {
    if n.is_element("summary") || doc.is_ignored(n) {
        return None;
    }
    let is_img_input = n.is_element("input")
        && n.attr("type")
            .is_some_and(|t| t.trim().eq_ignore_ascii_case("image"));
    // Ein `<button role="none">`, dessen Rolle greift (deaktiviert, ohne
    // globales ARIA), ist kein Button mehr (WAI-ARIA 1.2,
    // „Presentational Roles Conflict Resolution"; ACT 97a4e1).
    let role = doc.role(n);
    let is_button = role.as_deref() == Some("button")
        || (n.is_element("button") && !matches!(role.as_deref(), Some("none" | "presentation")));
    if !is_button && !is_img_input {
        return None;
    }
    if is_button && !named(doc, n) {
        return Some(ButtonName::Missing);
    }
    let name = doc.accessible_name(n)?;
    let norm = key(&name);
    let img_ext = is_img_input
        && [".png", ".jpg", ".jpeg", ".gif", ".svg", ".webp", ".avif"]
            .iter()
            .any(|e| norm.ends_with(e));
    Some(ButtonName::Named {
        name,
        is_button,
        generic: !norm.is_empty() && (GENERIC_BUTTONS.contains(&norm.as_str()) || img_ext),
    })
}

fn button_names<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        match button_name(doc, n) {
            Some(ButtonName::Missing) => out.push(
                Finding::fail(
                    "buttons/name-missing",
                    pick!(
                        locale,
                        "The button has no accessible name.",
                        "Der Button hat keinen zugänglichen Namen.",
                    ),
                )
                .with_severity(Severity::Critical)
                .with_wcag(["4.1.2"])
                .at(at(n.id())),
            ),
            Some(ButtonName::Named { generic: true, .. }) => crate::emit(
                out,
                false,
                "buttons/generic-name",
                pick!(
                    locale,
                    "The button name does not describe its action.",
                    "Der Button-Name beschreibt seine Aktion nicht.",
                ),
                Severity::Medium,
                &["2.4.6", "1.1.1"],
                n.id(),
            ),
            _ => {}
        }
    }
}

/// Die Bildrollen, für die ACT 7d6734 einen Namen verlangt.
fn graphic_role<'a, N: Node<'a>>(n: N) -> bool {
    n.attr("role").is_some_and(|r| {
        r.split_whitespace().next().is_some_and(|x| {
            ["img", "graphics-document", "graphics-symbol"]
                .iter()
                .any(|b| x.eq_ignore_ascii_case(b))
        })
    })
}

fn svg_names<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for n in elements(doc) {
        // Ein Element im SVG mit ausdrücklicher Bildrolle (`<circle
        // role="graphics-symbol">`) braucht einen Namen wie das `<svg>`
        // selbst (ACT 7d6734).
        let part = !n.is_element("svg") && graphic_role(n) && in_svg(n);
        if !(n.is_element("svg") || part) || doc.is_ignored(n) {
            continue;
        }
        // Rein dekoratives SVG ist korrekt ausgezeichnet und gemeint.
        if n.attr("role").is_some_and(|r| {
            r.split_whitespace().next().is_some_and(|x| {
                x.eq_ignore_ascii_case("presentation") || x.eq_ignore_ascii_case("none")
            })
        }) || n.attr("aria-hidden") == Some("true")
        {
            continue;
        }
        // Das Icon in einem benannten Link oder Button: Der Name des
        // Bedienelements trägt die Aussage, die Grafik braucht keinen eigenen.
        // Beleg: auditmysite `is_graphic_in_named_control` (mit.edu).
        if a11y_dom::ancestors(n).any(|a| {
            (a.is_element("a")
                || a.is_element("button")
                || a.attr("role").is_some_and(|r| {
                    r.split_whitespace().next().is_some_and(|x| {
                        x.eq_ignore_ascii_case("link") || x.eq_ignore_ascii_case("button")
                    })
                }))
                && named(doc, a)
        }) {
            continue;
        }
        // Verstoß nur mit ausdrücklicher Bildrolle (ACT 7d6734): Sie sagt,
        // dass die Grafik etwas mitteilt. Ein SVG ohne Rolle kann ebenso gut
        // Schmuck neben Text sein — `REVIEW` (auditmysite#779).
        // Ein `<svg>` ohne Rolle, das Teile mit eigener Bildrolle enthält:
        // Diese tragen die Aussage und werden selbst geprüft.
        if !graphic_role(n) && descendants(n).any(|d| graphic_role(d) && in_svg(d)) {
            continue;
        }
        if !named(doc, n) {
            let image = graphic_role(n);
            let text = pick!(
                locale,
                "The SVG has no accessible name and is not marked decorative.",
                "Das SVG hat keinen zugänglichen Namen und ist nicht als dekorativ ausgezeichnet."
            );
            let f = if image {
                Finding::fail("svg/name-missing", text)
            } else {
                Finding::review("svg/name-missing", text)
            };
            out.push(
                f.with_severity(Severity::High)
                    .with_wcag(["1.1.1"])
                    .at(at(n.id())),
            );
        }
    }
}

/// Gleicher Linktext, unterschiedliches Ziel — für Screenreader-Nutzer, die
/// sich eine Linkliste ausgeben lassen, nicht unterscheidbar.
/// Namen, die für sich genommen nichts über das Ziel sagen.
///
/// Wer eine Liste aller Links abruft — Screenreader können das —, hört eine
/// Folge von „mehr", „hier", „weiterlesen". Welcher wohin führt, steht nur im
/// umgebenden Text, den diese Liste nicht mitliefert.
///
/// Übernommen aus auditmysites `link_purpose` (casoon/barrierlab#13, Plan 98):
/// 15 Sprachen und, anders als die frühere enge Liste, auch Beschriftungen wie
/// „Start", „Weiter", „Download" oder „Info" — sie benennen eine Handlung,
/// aber kein Ziel. Ob der Zusammenhang das Ziel klärt, entscheidet
/// [`has_context`] über die Schwere, nicht über die Meldung.
struct WordList(&'static str);

impl WordList {
    fn contains(&self, s: &&str) -> bool {
        self.0.split('\0').any(|w| w == *s)
    }
}

const MEANINGLESS: WordList = WordList(concat!(
    "click here\0click\0here\0read more\0more\0learn more\0info\0information\0",
    "details\0link\0this link\0link here\0go\0continue\0download\0view\0",
    "see more\0see all\0read\0begin\0submit\0next\0previous\0weiterlesen\0",
    "mehr erfahren\0mehr\0mehr dazu\0mehr lesen\0hier klicken\0klick hier\0",
    "klicken sie hier\0siehe hier\0hier\0weiter\0dieser link\0alle anzeigen\0",
    "ansehen\0jetzt lesen\0öffnen\0cliquez ici\0ici\0en savoir plus\0",
    "lire la suite\0lire plus\0plus\0voir plus\0voir tout\0continuer\0",
    "télécharger\0suivant\0précédent\0commencer\0haz clic aquí\0aquí\0leer más\0",
    "más\0saber más\0ver más\0ver todo\0continuar\0descargar\0siguiente\0",
    "anterior\0empezar\0clicca qui\0qui\0leggi di più\0scopri di più\0più\0",
    "vedi di più\0vedi tutto\0continua\0scarica\0successivo\0precedente\0inizia\0",
    "clique aqui\0aqui\0leia mais\0saiba mais\0mais\0ver mais\0ver tudo\0baixar\0",
    "próximo\0começar\0klik hier\0meer lezen\0lees meer\0meer\0bekijk meer\0",
    "volgende\0vorige\0downloaden\0beginnen\0klicka här\0här\0läs mer\0mer\0",
    "nästa\0föregående\0ladda ner\0börja\0klikk her\0her\0les mer\0neste\0",
    "forrige\0last ned\0klik her\0læs mere\0mere\0næste\0klikkaa tästä\0",
    "lue lisää\0lisää\0seuraava\0edellinen\0lataa\0kliknij tutaj\0tutaj\0",
    "czytaj więcej\0więcej\0następny\0poprzedni\0pobierz\0buraya tıklayın\0",
    "devamını oku\0daha fazla\0sonraki\0önceki\0indir\0klikněte zde\0zde\0",
    "číst více\0více\0další\0předchozí\0stáhnout\0citește mai mult\0mai mult\0",
    "următor\0descărcați\0tovább olvas\0több\0következő\0előző\0letöltés\0...\0",
    ">\0>>\0→",
));

/// Für 2.4.9 (AAA) reicht der Linktext allein; Zusammenhang zählt nicht.
/// Deshalb eine weitere Liste: Wörter, die eine Handlung oder Gattung nennen,
/// aber kein Ziel („Seite", „Artikel", „Öffnen", „Speichern").
const ONLY_LINK_TEXT_VAGUE: WordList = WordList(concat!(
    "click here\0click\0here\0read more\0more\0learn more\0info\0information\0",
    "details\0link\0this link\0go\0continue\0download\0view\0see more\0see all\0",
    "read\0begin\0submit\0next\0previous\0page\0article\0post\0weiterlesen\0",
    "mehr erfahren\0mehr\0hier klicken\0klicken sie hier\0hier\0weiter\0",
    "alle anzeigen\0ansehen\0jetzt lesen\0öffnen\0seite\0yes\0no\0ok\0okay\0",
    "open\0close\0show\0hide\0toggle\0buy\0get\0add\0remove\0edit\0update\0save\0",
    "send\0try\0see\0...\0>\0>>\0→\0»",
));

/// Der Vergleichsschlüssel eines Linknamens: getrimmt, kleingeschrieben,
/// ohne nachgestellte Pfeile und Satzzeichen („Mehr ›", „Weiter →").
fn key(name: &str) -> String {
    let t = lower(name.trim());
    let without = t
        .trim_end_matches(['.', '!', '…', '>', '›', '→', '»'])
        .trim();
    // Reine Zeichenfolgen wie „..." oder „>>" behalten ihre Zeichen.
    if without.is_empty() {
        t
    } else {
        without.to_string()
    }
}

/// Links, die der Baum nicht auslässt, samt Namen: Elemente mit der Rolle
/// `link`, ohne gemeldete Rolle `a[href]` (2.4.4 und 2.4.9 gelten für jeden
/// Link, gleich wie die Rolle zustande kommt).
fn links_with_names<'d, D: Semantics>(doc: &'d D) -> Vec<(D::N<'d>, String)> {
    elements(doc)
        .filter(|n| match doc.role(*n) {
            Some(r) => r == "link",
            None => n.is_element("a") && n.has_attr("href"),
        })
        .filter(|n| !doc.is_ignored(*n))
        .filter_map(|n| {
            let name = doc.accessible_name(n)?;
            let name = name.trim().to_string();
            (!name.is_empty()).then_some((n, name))
        })
        .collect()
}

/// Ob der Zusammenhang den Zweck des Links programmatisch bestimmbar macht
/// (2.4.4): eine Beschreibung, Text direkt daneben, Text im selben Absatz,
/// Listenpunkt oder in derselben Tabellenzelle, oder eine Überschrift davor im
/// selben Baustein (Technik H80) — eine Teaserkarte „Building Information
/// Modeling … Mehr erfahren" nennt ihren Zweck so. Höchstens vier Ebenen
/// hinauf: eine ferne Überschrift ist kein Kontext für diesen Link.
fn has_context<'a, D: Semantics>(doc: &'a D, link: D::N<'a>) -> bool {
    if link
        .attr("aria-describedby")
        .is_some_and(|v| !v.trim().is_empty())
    {
        return true;
    }
    let mut current = link;
    for depth in 0..4 {
        let Some(parent) = current.parent() else {
            break;
        };
        let container = ["p", "li", "td", "th", "dd"]
            .iter()
            .any(|t| parent.is_element(t));
        if (depth == 0 && text_next_to(doc, parent, link))
            || (container && text_except(doc, parent, link))
            || heading_before(doc, parent, link)
        {
            return true;
        }
        current = parent;
    }
    false
}

fn visible_text<'a, D: Semantics>(doc: &'a D, n: D::N<'a>) -> bool {
    n.kind() == a11y_dom::NodeKind::Text
        && !n.text().trim().is_empty()
        && !a11y_dom::ancestors(n).any(|a| doc.is_ignored(a))
}

/// Text als Geschwister des Links, unmittelbar oder in einem `<p>`.
fn text_next_to<'a, D: Semantics>(doc: &'a D, parent: D::N<'a>, link: D::N<'a>) -> bool {
    parent.children().filter(|k| *k != link).any(|k| {
        visible_text(doc, k)
            || (k.is_element("p") && a11y_dom::descendants(k).any(|t| visible_text(doc, t)))
    })
}

/// Text irgendwo im Teilbaum von `container`, außerhalb des Links.
fn text_except<'a, D: Semantics>(doc: &'a D, container: D::N<'a>, link: D::N<'a>) -> bool {
    a11y_dom::descendants(container)
        .filter(|n| *n != link && !a11y_dom::ancestors(*n).any(|a| a == link))
        .any(|n| visible_text(doc, n))
}

/// Eine benannte Überschrift in `container`, die in Dokumentreihenfolge vor
/// dem Link steht.
fn heading_before<'a, D: Semantics>(doc: &'a D, container: D::N<'a>, link: D::N<'a>) -> bool {
    for n in a11y_dom::descendants(container) {
        if n == link {
            return false;
        }
        let is_heading = ["h1", "h2", "h3", "h4", "h5", "h6"]
            .iter()
            .any(|t| n.is_element(t))
            || doc.role(n).as_deref() == Some("heading");
        if is_heading && !doc.is_ignored(n) && named(doc, n) {
            return true;
        }
    }
    false
}

/// Heuristisch: Die Liste kann einen Namen treffen, der im Zusammenhang doch
/// eindeutig ist. Deshalb `REVIEW`, nicht `FAIL` — mit erkennbarem Kontext
/// als Low, ohne als Medium.
fn generic_link_names<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for (n, name) in links_with_names(doc) {
        if !MEANINGLESS.contains(&key(&name).as_str()) {
            continue;
        }
        let context = has_context(doc, n);
        let message = if context {
            tr!(
                locale,
                "The link text \"{}\" says nothing about its target; the surrounding text may explain it.",
                "Der Linktext \"{}\" sagt nichts über das Ziel; der umgebende Text erklärt es womöglich.",
                name
            )
        } else {
            tr!(
                locale,
                "The link text \"{}\" says nothing about its target.",
                "Der Linktext \"{}\" sagt nichts über das Ziel.",
                name
            )
        };
        crate::emit(
            out,
            false,
            "links/generic-name",
            &message,
            if context {
                Severity::Low
            } else {
                Severity::Medium
            },
            &["2.4.4"],
            n.id(),
        );
    }
}

/// Eine nackte Adresse als Linktext („https://…", „www.…") — vorgelesen ein
/// Zeichensalat, und sie sagt nicht, was dort steht. Mit erkennbarem Kontext
/// keine Meldung.
fn url_link_names<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for (n, name) in links_with_names(doc) {
        if !looks_like_url(&name) || has_context(doc, n) {
            continue;
        }
        crate::emit(
            out,
            false,
            "links/url-name",
            &tr!(
                locale,
                "The link text is a bare address: \"{}\".",
                "Der Linktext ist eine nackte Adresse: \"{}\".",
                name
            ),
            Severity::Low,
            &["2.4.4"],
            n.id(),
        );
    }
}

fn looks_like_url(text: &str) -> bool {
    let t = lower(text.trim());
    t.starts_with("http://")
        || t.starts_with("https://")
        || t.starts_with("www.")
        || (!t.contains(' ') && [".com", ".org", ".net"].iter().any(|e| t.contains(e)))
}

/// Ein einzelnes Zeichen als Linkname („x", „i"). Ziffern bleiben außen vor:
/// Seitenzahlen einer Blätternavigation sind im Zusammenhang verständlich.
/// Zeichen aus [`MEANINGLESS`] meldet `links/generic-name`.
fn single_character_link_names<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for (n, name) in links_with_names(doc) {
        let mut character = name.chars();
        let (Some(c), None) = (character.next(), character.next()) else {
            continue;
        };
        if c.is_ascii_digit() || MEANINGLESS.contains(&key(&name).as_str()) {
            continue;
        }
        let punct = matches!(
            c,
            '.' | ',' | ';' | ':' | '_' | '|' | '/' | '\\' | '!' | '·' | '•' | '…'
        );
        crate::emit(
            out,
            punct,
            "links/single-character-name",
            &tr!(
                locale,
                "The link is named by a single character: \"{}\".",
                "Der Link heißt nur \"{}\" — ein einzelnes Zeichen.",
                name
            ),
            Severity::Medium,
            &["2.4.4"],
            n.id(),
        );
    }
}

/// Hinweise im Linknamen, dass ein neues Fenster oder Tab aufgeht.
const NEW_WINDOW: &[&str] = &[
    "new window",
    "new tab",
    "opens in",
    "(external)",
    "external link",
    "[external]",
    "neues fenster",
    "neuem fenster",
    "neuen tab",
    "neuer tab",
    "neuem tab",
    "öffnet in",
    "externer link",
    "(extern)",
];

/// `target="_blank"` ohne Ankündigung im Namen (Technik G201, 3.2.5 AAA).
/// auditmysite prüfte hier `aria-haspopup` statt `target` — das traf nie den
/// gemeinten Fall.
fn new_window_links<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for (n, name) in links_with_names(doc) {
        let small = lower(&name);
        if n.attr("target")
            .is_some_and(|t| t.trim().eq_ignore_ascii_case("_blank"))
            && !NEW_WINDOW.iter().any(|h| small.contains(h))
        {
            crate::emit(
                out,
                false,
                "links/new-window-unannounced",
                &tr!(
                    locale,
                    "The link \"{}\" opens a new window without saying so.",
                    "Der Link \"{}\" öffnet ein neues Fenster, ohne es anzukündigen.",
                    name
                ),
                Severity::Low,
                &["3.2.5"],
                n.id(),
            );
        }
        if let Some(href) = n.attr("href") {
            let path = href
                .trim()
                .split(['?', '#'])
                .next()
                .unwrap_or("")
                .trim_end_matches('/');
            if let Some((_, ext)) = path.rsplit_once('.')
                && !ext.contains('/')
                && ext.len() <= 5
                && let Some(keywords) = file_format_keywords(&ext.to_ascii_lowercase())
                && !keywords.iter().any(|k| small.contains(k))
            {
                crate::emit(
                    out,
                    false,
                    "links/file-format-unannounced",
                    pick!(
                        locale,
                        "Link points to a non-HTML file without stating its format in the link text.",
                        "Link verweist auf eine Nicht-HTML-Datei, ohne das Format im Linktext zu nennen.",
                    ),
                    Severity::Low,
                    &["2.4.4"],
                    n.id(),
                );
            }
        }
    }
}

/// 2.4.9 (AAA): Der Linktext allein muss den Zweck nennen; Zusammenhang zählt
/// hier nicht.
fn purpose_link_only<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    for (n, name) in links_with_names(doc) {
        if !ONLY_LINK_TEXT_VAGUE.contains(&key(&name).as_str()) {
            continue;
        }
        crate::emit(
            out,
            false,
            "links/purpose-link-only",
            &tr!(
                locale,
                "The link text \"{}\" does not name its purpose on its own.",
                "Der Linktext \"{}\" nennt seinen Zweck nicht für sich allein.",
                name
            ),
            Severity::Low,
            &["2.4.9"],
            n.id(),
        );
    }
}

fn ambiguous_link_names<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    use std::collections::{HashMap, HashSet};
    // In Dokumentreihenfolge: Die Reihenfolge der Befunde darf nicht von der
    // Hashfunktion abhängen.
    let mut links: Vec<(NodeId, String, String)> = Vec::new();

    for n in elements(doc) {
        if doc.is_ignored(n) {
            continue;
        }
        let is_link = match doc.role(n).as_deref() {
            Some("link") => true,
            Some(_) => false,
            None => n.is_element("a") && n.has_attr("href"),
        };
        if !is_link {
            continue;
        }
        let Some(name) = doc.accessible_name(n) else {
            continue;
        };
        let target = n
            .attr("href")
            .or_else(|| n.attr("xlink:href"))
            .or_else(|| n.attr("onclick"));
        let Some(href) = target else {
            continue;
        };
        let key = lower(name.trim());
        if key.is_empty() {
            continue;
        }
        links.push((n.id(), key, href.to_string()));
    }

    let mut targets: HashMap<&str, HashSet<&str>> = HashMap::new();
    for (_, name, href) in &links {
        targets.entry(name).or_default().insert(href);
    }
    for (id, name, _) in &links {
        // gleicher Text, gleiches Ziel: unproblematisch
        if targets[name.as_str()].len() < 2 {
            continue;
        }
        crate::emit(
            out,
            false,
            "links/ambiguous-name",
            &tr!(
                locale,
                "Several links are named \"{name}\" but point to different targets.",
                "Mehrere Links heißen \"{name}\", zeigen aber auf verschiedene Ziele."
            ),
            Severity::Medium,
            &["2.4.4"],
            *id,
        );
    }
}

const GENERIC_BUTTONS: &[&str] = &[
    "click",
    "click here",
    "here",
    "button",
    "image",
    "graphic",
    "icon",
    "img",
    "photo",
    "picture",
    "klicken",
    "hier klicken",
    "hier",
    "schaltfläche",
    "bild",
    "grafik",
];

fn file_format_keywords(ext: &str) -> Option<&'static [&'static str]> {
    Some(match ext {
        "pdf" => &["pdf"],
        "doc" | "docx" | "odt" | "rtf" => &["doc", "docx", "word", "odt", "rtf"],
        "xls" | "xlsx" | "ods" | "csv" => &["xls", "xlsx", "excel", "ods", "csv"],
        "ppt" | "pptx" | "odp" => &["ppt", "pptx", "powerpoint", "odp"],
        "zip" => &["zip", "archiv", "archive"],
        "mp3" | "wav" | "ogg" | "flac" | "aac" | "m4a" | "wma" => &[
            "mp3", "wav", "ogg", "flac", "aac", "m4a", "audio", "sound", "podcast", "ton",
        ],
        "mp4" | "mov" | "webm" | "avi" | "wmv" | "mkv" | "m4v" => &[
            "mp4", "mov", "webm", "avi", "mkv", "video", "film", "clip", "movie",
        ],
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "svg" | "bmp" | "tif" | "tiff" => &[
            "jpg", "jpeg", "png", "gif", "webp", "svg", "image", "photo", "picture", "bild",
            "foto", "grafik",
        ],
        _ => return None,
    })
}

// --- forms/duplicate-label --------------------------------------------------

fn duplicate_form_labels<D: Semantics>(doc: &D, locale: Locale, out: &mut Vec<Finding>) {
    // Gruppiert nach (form, fieldset, tr, normalisierter Name): so lösen zwei
    // gleich beschriftete Felder in getrennten Feldgruppen (Rechnungs-/Liefer-
    // adresse) oder Tabellenzeilen keinen Fehlalarm aus. `Vec` statt `HashMap`
    // spart eine eigene HashMap-Monomorphisierung im WASM-Artefakt.
    let mut seen: Vec<([Option<NodeId>; 3], String, bool)> = Vec::new();
    for n in elements(doc) {
        if doc.is_ignored(n) || !matches!(n.local_name(), "input" | "select" | "textarea") {
            continue;
        }
        if n.is_element("input")
            && n.attr("type").is_some_and(|t| {
                matches!(
                    t.trim().to_ascii_lowercase().as_str(),
                    "hidden" | "radio" | "checkbox" | "submit" | "button" | "reset" | "image"
                )
            })
        {
            continue;
        }
        let Some(name) = doc.accessible_name(n) else {
            continue;
        };
        let norm = lower(&name.split_whitespace().collect::<Vec<_>>().join(" "));
        if norm.is_empty() {
            continue;
        }
        let ctx = [
            a11y_dom::ancestors(n)
                .find(|a| a.is_element("form"))
                .map(|a| a.id()),
            a11y_dom::ancestors(n)
                .find(|a| a.is_element("fieldset"))
                .map(|a| a.id()),
            a11y_dom::ancestors(n)
                .find(|a| a.is_element("tr"))
                .map(|a| a.id()),
        ];
        if let Some((_, _, reported)) = seen.iter_mut().find(|(c, s, _)| *c == ctx && *s == norm) {
            if !*reported {
                *reported = true;
                crate::emit(
                    out,
                    false,
                    "forms/duplicate-label",
                    pick!(
                        locale,
                        "Multiple form fields share the same label; make labels distinct.",
                        "Mehrere Formularfelder tragen dieselbe Beschriftung; Labels eindeutig wählen.",
                    ),
                    Severity::Medium,
                    &["2.4.6", "3.3.2"],
                    n.id(),
                );
            }
        } else {
            seen.push((ctx, norm, false));
        }
    }
}

/// Die Deklarationen. Siehe [`crate::structure::METAS`] zur Begründung der
/// Trennung von den Funktionen.
pub const METAS: &[Meta] = &[
    Meta {
        ids: &["links/name-missing"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["2.4.4", "4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::Critical,
        help: "Every link needs a name that describes its target.",
        help_de: de_text!("Jeder Link braucht einen Namen, der sein Ziel beschreibt."),
    },
    Meta {
        ids: &["buttons/name-missing", "buttons/generic-name"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["4.1.2", "2.4.6", "1.1.1"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::Critical,
        help: "Every button needs a descriptive name that states what it does.",
        help_de: de_text!("Jeder Button braucht einen beschreibenden Namen für seine Wirkung."),
    },
    Meta {
        ids: &["svg/name-missing"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["1.1.1"],
        primary_wcag: Some("1.1.1"),
        severity: Severity::High,
        help: "Informative SVGs need a name, decorative ones role=\"presentation\".",
        help_de: de_text!(
            "Informative SVGs brauchen einen Namen, dekorative role=\"presentation\"."
        ),
    },
    Meta {
        ids: &["links/ambiguous-name"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["2.4.4"],
        primary_wcag: Some("2.4.4"),
        severity: Severity::Medium,
        help: "Links with the same name should point to the same target.",
        help_de: de_text!("Gleich benannte Links sollten auf dasselbe Ziel zeigen."),
    },
    Meta {
        ids: &["links/generic-name"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["2.4.4"],
        primary_wcag: Some("2.4.4"),
        severity: Severity::Medium,
        help: "Link text should say where it leads without the surrounding sentence.",
        help_de: de_text!("Der Linktext soll auch ohne den umgebenden Satz sagen, wohin er führt."),
    },
    Meta {
        ids: &["links/url-name"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["2.4.4"],
        primary_wcag: Some("2.4.4"),
        severity: Severity::Low,
        help: "A bare address as link text does not say what the target contains.",
        help_de: de_text!("Eine nackte Adresse als Linktext sagt nicht, was das Ziel enthält."),
    },
    Meta {
        ids: &["links/single-character-name"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["2.4.4"],
        primary_wcag: Some("2.4.4"),
        severity: Severity::Medium,
        help: "A single character does not name a link's target.",
        help_de: de_text!("Ein einzelnes Zeichen benennt kein Linkziel."),
    },
    Meta {
        ids: &[
            "links/new-window-unannounced",
            "links/file-format-unannounced",
        ],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["3.2.5", "2.4.4"],
        primary_wcag: Some("3.2.5"),
        severity: Severity::Low,
        help: "Announce in the link text when a link opens a new window or points to a non-HTML file.",
        help_de: de_text!(
            "Im Linktext ankündigen, wenn ein Link ein neues Fenster öffnet oder auf eine Nicht-HTML-Datei zeigt."
        ),
    },
    Meta {
        ids: &["links/purpose-link-only"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["2.4.9"],
        primary_wcag: Some("2.4.9"),
        severity: Severity::Low,
        help: "The link text alone should name the link's purpose.",
        help_de: de_text!("Der Linktext allein soll den Zweck des Links nennen."),
    },
    Meta {
        ids: &["aria/attribute-not-allowed", "aria/attribute-prohibited"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::High,
        help: "Use only ARIA attributes the element's role supports.",
        help_de: de_text!("Nur ARIA-Attribute verwenden, die die Rolle des Elements unterstützt."),
    },
    Meta {
        ids: &[
            "aria/required-parent-missing",
            "aria/required-children-missing",
        ],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1", "4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::High,
        help: "Roles that belong together must be nested as WAI-ARIA requires.",
        help_de: de_text!(
            "Zusammengehörige Rollen müssen verschachtelt sein, wie WAI-ARIA es verlangt."
        ),
    },
    Meta {
        ids: &["names/required-missing"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::High,
        help: "Elements whose role requires a name (fields, toggles, menu items, tabs, …) need one.",
        help_de: de_text!(
            "Elemente, deren Rolle einen Namen verlangt (Felder, Schalter, Menüpunkte, Tabs, …), brauchen einen."
        ),
    },
    Meta {
        ids: &["names/indicator-name-missing"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["1.1.1"],
        primary_wcag: Some("1.1.1"),
        severity: Severity::High,
        help: "A meter or progress bar needs an accessible name saying what it measures.",
        help_de: de_text!(
            "Eine Messanzeige oder ein Fortschrittsbalken braucht einen zugänglichen Namen, der sagt, was gemessen wird."
        ),
    },
    Meta {
        ids: &["images/role-img-name-missing"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["1.1.1"],
        primary_wcag: Some("1.1.1"),
        severity: Severity::High,
        help: "An element with role=\"img\" needs an accessible name, usually via aria-label or aria-labelledby.",
        help_de: de_text!(
            "Ein Element mit role=\"img\" braucht einen zugänglichen Namen, meist per aria-label oder aria-labelledby."
        ),
    },
    Meta {
        ids: &["names/symbol-only"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::Medium,
        help: "An accessible name should be words, not a single symbol.",
        help_de: de_text!(
            "Ein zugänglicher Name sollte aus Wörtern bestehen, nicht aus einem einzelnen Symbol."
        ),
    },
    Meta {
        ids: &["names/description-duplicates-name"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::Low,
        help: "A description that only repeats the accessible name adds nothing; drop it or say more.",
        help_de: de_text!(
            "Eine Beschreibung, die nur den zugänglichen Namen wiederholt, bringt nichts; weglassen oder mehr sagen."
        ),
    },
    Meta {
        ids: &["dialog/name-missing"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::High,
        help: "Every dialog needs a name, usually via aria-labelledby on its heading.",
        help_de: de_text!(
            "Jeder Dialog braucht einen Namen, meist per aria-labelledby auf seine Überschrift."
        ),
    },
    Meta {
        ids: &["dialog/modal-unmarked"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::Medium,
        help: "A modal dialog should carry aria-modal=\"true\".",
        help_de: de_text!("Ein modaler Dialog sollte aria-modal=\"true\" tragen."),
    },
    Meta {
        ids: &["summary/name-missing"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::High,
        help: "The <summary> of a <details> element needs text.",
        help_de: de_text!("Die <summary> eines <details>-Elements braucht Text."),
    },
    Meta {
        ids: &["status/live-overridden"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["4.1.3"],
        primary_wcag: Some("4.1.3"),
        severity: Severity::High,
        help: "Live regions should keep the aria-live their role implies.",
        help_de: de_text!("Live-Regionen sollten das aria-live behalten, das ihre Rolle vorgibt."),
    },
    Meta {
        ids: &["label-in-name/mismatch"],
        tier: Tier::Semantics,
        scope: Scope::Rendered,
        wcag: &["2.5.3"],
        primary_wcag: Some("2.5.3"),
        severity: Severity::Medium,
        help: "The accessible name must contain the visible label text.",
        help_de: de_text!("Der zugängliche Name muss den sichtbaren Beschriftungstext enthalten."),
    },
    Meta {
        ids: &["forms/purpose-missing"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.5"],
        primary_wcag: Some("1.3.5"),
        severity: Severity::Medium,
        help: "Fields asking for information about the user carry the matching autocomplete token.",
        help_de: de_text!(
            "Felder, die nach Angaben zur Person fragen, tragen die passende autocomplete-Angabe."
        ),
    },
    Meta {
        ids: &["forms/required-unmarked", "forms/instructions-missing"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["3.3.2"],
        primary_wcag: Some("3.3.2"),
        severity: Severity::Medium,
        help: "Required fields and expected formats are stated in the label or description.",
        help_de: de_text!(
            "Pflichtfelder und erwartete Formate stehen in Beschriftung oder Beschreibung."
        ),
    },
    Meta {
        ids: &["forms/title-only-label"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1"],
        primary_wcag: Some("1.3.1"),
        severity: Severity::Medium,
        help: "A field should have a visible label, not only a title attribute.",
        help_de: de_text!(
            "Ein Feld sollte eine sichtbare Beschriftung haben, nicht nur ein title-Attribut."
        ),
    },
    Meta {
        ids: &["forms/group-name-missing"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1", "3.3.2"],
        primary_wcag: Some("3.3.2"),
        severity: Severity::Medium,
        help: "A fieldset needs a legend, a form group a name.",
        help_de: de_text!("Ein fieldset braucht eine legend, eine Formulargruppe einen Namen."),
    },
    Meta {
        ids: &["landmarks/not-unique"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1"],
        primary_wcag: Some("1.3.1"),
        severity: Severity::Medium,
        help: "Landmarks of the same role should have distinct names.",
        help_de: de_text!("Landmarks derselben Rolle sollten unterscheidbare Namen haben."),
    },
    Meta {
        ids: &[
            "landmarks/not-top-level",
            "landmarks/banner-duplicate",
            "landmarks/contentinfo-duplicate",
        ],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &[],
        primary_wcag: None,
        severity: Severity::Medium,
        help: "banner, contentinfo and main belong at the top level; banner and contentinfo at most once.",
        help_de: de_text!(
            "banner, contentinfo und main gehören auf die oberste Ebene; banner und contentinfo höchstens einmal."
        ),
    },
    Meta {
        ids: &["landmarks/content-outside"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &[],
        primary_wcag: None,
        severity: Severity::Medium,
        help: "All content belongs inside a landmark.",
        help_de: de_text!("Aller Inhalt gehört in eine Landmark."),
    },
    Meta {
        ids: &[
            "keyboard/focusable-no-role",
            "keyboard/interactive-not-focusable",
        ],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["2.1.1"],
        primary_wcag: Some("2.1.1"),
        severity: Severity::High,
        help: "Interactive roles must be focusable; focusable elements need an interactive role.",
        help_de: de_text!(
            "Interaktive Rollen müssen fokussierbar sein; fokussierbare Elemente brauchen eine interaktive Rolle."
        ),
    },
    Meta {
        ids: &["dialog/focusable-missing"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["2.4.3"],
        primary_wcag: Some("2.4.3"),
        severity: Severity::Medium,
        help: "A dialog needs at least one focusable element.",
        help_de: de_text!("Ein Dialog braucht mindestens ein fokussierbares Element."),
    },
    Meta {
        ids: &["patterns/accordion-controls-missing"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::Low,
        help: "An expanded button should reference the region it controls with aria-controls.",
        help_de: de_text!(
            "Ein aufgeklappter Button sollte per aria-controls auf den gesteuerten Bereich verweisen."
        ),
    },
    Meta {
        ids: &["frames/name-missing"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::High,
        help: "Every iframe needs a name, usually a title saying what it contains.",
        help_de: de_text!(
            "Jeder Rahmen braucht einen Namen, meist einen title, der sagt, was er enthält."
        ),
    },
    Meta {
        ids: &["forms/duplicate-label"],
        tier: Tier::Semantics,
        scope: Scope::AccessibilityTree,
        wcag: &["2.4.6", "3.3.2"],
        primary_wcag: Some("2.4.6"),
        severity: Severity::Medium,
        help: "Give distinct labels to form controls within the same form group.",
        help_de: de_text!(
            "Formularfeldern innerhalb derselben Gruppe eindeutige Beschriftungen geben."
        ),
    },
];

/// Die Auswertungsfunktionen, in derselben Reihenfolge wie [`METAS`].
pub(crate) fn functions<D: Semantics>() -> [fn(&D, Locale, &mut Vec<Finding>); 33] {
    [
        link_names,
        button_names,
        svg_names,
        ambiguous_link_names,
        generic_link_names,
        url_link_names,
        single_character_link_names,
        new_window_links,
        purpose_link_only,
        crate::aria::attributes_allowed,
        crate::aria::required_context,
        crate::names::required_names,
        crate::names::indicator_names,
        crate::names::role_img_names,
        crate::names::symbol_names,
        crate::names::description_duplicates_name,
        crate::names::dialog_names,
        crate::names::dialog_modal,
        crate::names::summary_names,
        crate::names::live_regions,
        crate::names::label_in_name,
        crate::forms::purpose_missing,
        crate::forms::instructions,
        crate::forms::title_only,
        crate::forms::group_name_missing,
        crate::landmarks::not_unique,
        crate::landmarks::structure,
        crate::landmarks::content_outside,
        crate::landmarks::keyboard,
        crate::landmarks::dialog_focusable,
        crate::landmarks::accordion_controls,
        crate::media::frame_names,
        duplicate_form_labels,
    ]
}

const _: () = assert!(METAS.len() == 33);

pub(crate) const RUN_METAS: [crate::registry::RunMeta; 33] = crate::registry::run_metas(METAS);

/// Alle Tier-2-Regeln.
pub fn rules<D: Semantics>() -> Vec<SemanticsRule<D>> {
    METAS
        .iter()
        .zip(functions::<D>())
        .map(|(meta, run)| SemanticsRule { meta: *meta, run })
        .collect()
}
