//! Tier-1-Regeln: entscheidbar allein aus Tags, Attributen, Text und Hierarchie.
//!
//! Die Auswertungsfunktionen liegen nach Thema in den Untermodulen; hier stehen
//! die gemeinsamen Hilfen, die Deklarationen ([`METAS`]) und ihre Zuordnung.

mod aria;
mod document;
mod focus;
mod forms;
mod headings;
mod images;
mod landmarks;
mod lists;
mod tables;

use a11y_dom::{Document, Node, NodeId, Tier};
use a11y_report::{Finding, Location, Severity};

use crate::locale::{Locale, de_text};
use crate::registry::{Meta, StructureRule};
use crate::visibility::Scope;

pub(crate) use aria::VALID_ROLES;
pub(crate) use document::{PageLang, is_plausible_lang, page_lang, primary_subtag_unverified};
pub use focus::per_tab_reachable;
pub(crate) use headings::{Naming, labelledby};
pub(crate) use images::{alternative_without_alt, explicitly_decorative};
pub(crate) use landmarks::is_document_wide;
pub(crate) use lists::{is_list, is_list_item, list_children};

use aria::{aria_references, aria_required_attributes, aria_roles, duplicate_ids};
use document::{blink_element, lang, title, viewport};
use focus::{hidden_focusable, tabindex};
use forms::form_labels;
use headings::headings;
use images::images;
use landmarks::{landmarks, skip_link};
use lists::{list_structure, visual_lists};
use tables::table_headers;

fn at(id: NodeId) -> Location {
    crate::node_loc(id)
}

/// Ein Element im Textfluss, das keine Zeile umbricht. `<br>` zählt nicht dazu.
pub(crate) fn is_phrasing<'a, N: Node<'a>>(n: N) -> bool {
    matches!(
        n.local_name(),
        "a" | "abbr"
            | "b"
            | "bdi"
            | "bdo"
            | "cite"
            | "code"
            | "em"
            | "font"
            | "i"
            | "img"
            | "kbd"
            | "mark"
            | "q"
            | "s"
            | "small"
            | "span"
            | "strong"
            | "sub"
            | "sup"
            | "svg"
            | "time"
            | "u"
            | "var"
            | "wbr"
    )
}

/// Die wirksame explizite Rolle: das erste gültige Token aus `role`.
pub(crate) fn explicit_role<'a, N: Node<'a>>(n: N) -> Option<&'a str> {
    n.attr("role")?
        .split_whitespace()
        .find(|r| VALID_ROLES.contains(r))
}

/// Ob `role="none"`/`"presentation"` an diesem Element wirkt.
///
/// WAI-ARIA 1.2, § 9.3 (Presentational Roles Conflict Resolution): Ist das
/// Element fokussierbar oder trägt es ein globales ARIA-Attribut, ignoriert
/// der Browser die präsentationale Rolle und stellt die implizite aus.
/// `<img role="none" tabindex="0">` bleibt ein Bild, `<h1 role="none"
/// aria-label="">` eine Überschrift (ACT 23a2a8, ffd0e9). Die Prüfung selbst
/// steht in [`crate::aria::presentation_applies`].
pub(crate) fn presentational<'a, N: Node<'a>>(n: N) -> bool {
    crate::aria::presentation_applies(n)
}

/// Die Deklarationen. Getrennt von der Zuordnung zu Funktionen, damit sie auch
/// ohne konkreten Host lesbar sind — ein Host, der diesen Tier nicht bedient,
/// muss die Kennungen trotzdem benennen können.
pub const METAS: &[Meta] = &[
    Meta {
        ids: &["document/lang-missing", "document/lang-invalid"],
        tier: Tier::Structure,
        scope: Scope::Markup,
        wcag: &["3.1.1"],
        primary_wcag: Some("3.1.1"),
        severity: Severity::High,
        help: "The <html> element needs a valid lang attribute.",
        help_de: de_text!("Das <html>-Element braucht ein gültiges lang-Attribut."),
    },
    Meta {
        ids: &["document/title-missing", "document/title-empty"],
        tier: Tier::Structure,
        scope: Scope::Markup,
        wcag: &["2.4.2"],
        primary_wcag: Some("2.4.2"),
        severity: Severity::High,
        help: "Every page needs a meaningful <title>.",
        help_de: de_text!("Jede Seite braucht einen aussagekräftigen <title>."),
    },
    Meta {
        ids: &[
            "zoom/viewport-locked",
            "zoom/viewport-scale-limited",
            "zoom/viewport-missing",
        ],
        tier: Tier::Structure,
        scope: Scope::Markup,
        wcag: &["1.4.4"],
        primary_wcag: Some("1.4.4"),
        severity: Severity::High,
        help: "A viewport must be present and must not prevent zooming.",
        help_de: de_text!("Der Viewport muss vorhanden sein und darf Zoomen nicht verhindern."),
    },
    Meta {
        ids: &[
            "headings/empty",
            "headings/skip-level",
            "headings/h1-missing",
            "headings/h1-multiple",
            "headings/none",
        ],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1", "2.4.1", "2.4.6"],
        primary_wcag: Some("1.3.1"),
        severity: Severity::Medium,
        help: "Headings form the outline; do not skip levels.",
        help_de: de_text!("Überschriften bilden die Gliederung; Ebenen nicht überspringen."),
    },
    Meta {
        ids: &[
            "images/alt-missing",
            "images/alt-suspicious",
            "images/alt-empty-with-title",
            "images/presentation-with-alt",
            "images/alt-title-mismatch",
        ],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["1.1.1"],
        primary_wcag: Some("1.1.1"),
        severity: Severity::High,
        help: "Informative images need descriptive alt text.",
        help_de: de_text!("Informative Bilder brauchen einen beschreibenden Alt-Text."),
    },
    Meta {
        ids: &[
            "forms/label-missing",
            "forms/placeholder-as-label",
            "forms/label-multiple",
        ],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1", "3.3.2", "4.1.2"],
        primary_wcag: Some("3.3.2"),
        severity: Severity::Critical,
        help: "Every input needs an associated label.",
        help_de: de_text!("Jedes Eingabefeld braucht ein zugeordnetes Label."),
    },
    Meta {
        ids: &["aria/role-invalid", "aria/role-abstract"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::High,
        help: "Use only roles from the ARIA specification.",
        help_de: de_text!("Nur Rollen aus der ARIA-Spezifikation verwenden."),
    },
    Meta {
        ids: &["aria/reference-missing"],
        tier: Tier::Structure,
        scope: Scope::Markup,
        wcag: &["1.3.1", "4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::High,
        help: "ARIA references must point to IDs that exist.",
        help_de: de_text!("ARIA-Verweise müssen auf vorhandene IDs zeigen."),
    },
    Meta {
        ids: &["aria/required-attribute-missing"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::High,
        help: "A role that announces a state needs the attribute carrying it.",
        help_de: de_text!(
            "Eine Rolle, die einen Zustand ansagt, braucht das Attribut, das ihn trägt."
        ),
    },
    Meta {
        ids: &["ids/duplicate"],
        tier: Tier::Structure,
        scope: Scope::Markup,
        wcag: &["4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::Medium,
        help: "An ID that another element references must be unique.",
        help_de: de_text!("Eine ID, auf die ein anderes Element verweist, muss eindeutig sein."),
    },
    Meta {
        ids: &[
            "keyboard/positive-tabindex",
            "keyboard/accesskey-used",
            "keyboard/blur-trap",
        ],
        tier: Tier::Structure,
        scope: Scope::Rendered,
        wcag: &["2.4.3", "2.1.4", "2.1.2"],
        primary_wcag: Some("2.4.3"),
        severity: Severity::High,
        help: "Positive tabindex values break tab order, accesskey can conflict with shortcuts, and onblur must not trap focus.",
        help_de: de_text!(
            "Positive tabindex-Werte brechen die Tabreihenfolge, accesskey kann mit Kürzeln kollidieren und onblur darf den Fokus nicht einfangen."
        ),
    },
    Meta {
        ids: &["keyboard/hidden-focusable"],
        tier: Tier::Structure,
        scope: Scope::Rendered,
        wcag: &["1.3.1", "4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::High,
        help: "Focusable elements must not be aria-hidden.",
        help_de: de_text!("Fokussierbare Elemente dürfen nicht aria-hidden sein."),
    },
    Meta {
        ids: &[
            "lists/invalid-structure",
            "lists/empty",
            "lists/item-outside-list",
            "lists/term-without-definition",
        ],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1"],
        primary_wcag: Some("1.3.1"),
        severity: Severity::Medium,
        help: "<ul> and <ol> may only have <li> as direct children and must not be empty; \
               a list item must stand inside a list.",
        help_de: de_text!(
            "<ul> und <ol> dürfen als direkte Kinder nur <li> haben und nicht leer sein; \
                  ein Listeneintrag muss in einer Liste stehen."
        ),
    },
    Meta {
        ids: &[
            "tables/header-missing",
            "tables/name-missing",
            "tables/presentational-with-headers",
            "tables/nested",
        ],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1"],
        primary_wcag: Some("1.3.1"),
        severity: Severity::High,
        help: "Data tables need <th> header cells.",
        help_de: de_text!("Datentabellen brauchen <th>-Kopfzellen."),
    },
    Meta {
        ids: &[
            "landmarks/main-missing",
            "landmarks/main-duplicate",
            "landmarks/navigation-missing",
            "landmarks/banner-missing",
            "landmarks/contentinfo-missing",
        ],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1", "2.4.1"],
        primary_wcag: Some("1.3.1"),
        severity: Severity::High,
        help: "Landmarks structure the page for everyone who cannot see it.",
        help_de: de_text!("Landmarks gliedern die Seite für alle, die sie nicht sehen können."),
    },
    Meta {
        ids: &["keyboard/skip-link-missing"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["2.4.1"],
        primary_wcag: Some("2.4.1"),
        severity: Severity::Medium,
        help: "A skip link bypasses blocks that repeat before the content.",
        help_de: de_text!("Ein Sprunglink überspringt wiederkehrende Bereiche vor dem Inhalt."),
    },
    Meta {
        ids: &["aria/attribute-unknown"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::High,
        help: "Use only aria-* attributes defined by WAI-ARIA.",
        help_de: de_text!("Nur aria-*-Attribute verwenden, die WAI-ARIA definiert."),
    },
    Meta {
        ids: &["aria/attribute-value-invalid"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::High,
        help: "ARIA attributes need a value of their type.",
        help_de: de_text!("ARIA-Attribute brauchen einen Wert ihres Typs."),
    },
    Meta {
        ids: &["aria/presentation-conflict"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1", "4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::Medium,
        help: "An element marked as decorative needs no global ARIA attribute and no focus.",
        help_de: de_text!(
            "Ein als schmückend ausgezeichnetes Element braucht kein globales ARIA-Attribut \
                  und keinen Fokus."
        ),
    },
    Meta {
        ids: &["aria/presentational-children-focusable"],
        tier: Tier::Structure,
        // Auch unter aria-hidden hält die Tastatur an.
        scope: Scope::Rendered,
        wcag: &["1.3.1", "4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::High,
        help: "Buttons, checkboxes, tabs and similar roles must not contain focusable elements.",
        help_de: de_text!(
            "Buttons, Checkboxen, Tabs und ähnliche Rollen dürfen keine fokussierbaren \
                  Elemente enthalten."
        ),
    },
    Meta {
        ids: &["aria/owns-conflict"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::High,
        help: "An element may be owned by only one aria-owns.",
        help_de: de_text!("Ein Element darf nur einem aria-owns gehören."),
    },
    Meta {
        ids: &[
            "aria/tab-selected-missing",
            "aria/tabpanel-missing",
            "aria/combobox-popup-missing",
        ],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1", "4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::Medium,
        help: "Tabs mark the selected tab; an expanded combobox references its popup.",
        help_de: de_text!(
            "Tabs zeichnen den gewählten Tab aus; eine aufgeklappte Combobox verweist auf ihr Popup."
        ),
    },
    Meta {
        ids: &["popover/target-missing", "popover/target-invalid"],
        tier: Tier::Structure,
        scope: Scope::Markup,
        wcag: &["4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::Medium,
        help: "popovertarget must reference an element with the popover attribute.",
        help_de: de_text!("popovertarget muss auf ein Element mit popover-Attribut verweisen."),
    },
    Meta {
        ids: &["inert/dialog-inert"],
        tier: Tier::Structure,
        scope: Scope::Rendered,
        wcag: &["2.1.1", "4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::High,
        help: "An open dialog must not be inert.",
        help_de: de_text!("Ein offener Dialog darf nicht inert sein."),
    },
    crate::checklist::META,
    crate::checklist::META_MOTION,
    Meta {
        ids: &["forms/autocomplete-invalid"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.5"],
        primary_wcag: Some("1.3.5"),
        severity: Severity::Low,
        help: "autocomplete must use the autofill tokens of the HTML standard.",
        help_de: de_text!("autocomplete muss die Autofill-Angaben des HTML-Standards verwenden."),
    },
    Meta {
        ids: &["forms/error-unidentified"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["3.3.1"],
        primary_wcag: Some("3.3.1"),
        severity: Severity::Medium,
        help: "A field marked aria-invalid needs an error description via aria-describedby or aria-errormessage.",
        help_de: de_text!(
            "Ein als aria-invalid ausgezeichnetes Feld braucht eine Fehlerbeschreibung per aria-describedby oder aria-errormessage."
        ),
    },
    Meta {
        ids: &["forms/group-missing"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1"],
        primary_wcag: Some("1.3.1"),
        severity: Severity::Medium,
        help: "Radio buttons and checkboxes sharing a name belong in a fieldset with legend or a named group.",
        help_de: de_text!(
            "Optionsfelder und gleichnamige Kontrollkästchen gehören in ein fieldset mit legend oder eine benannte Gruppe."
        ),
    },
    Meta {
        ids: &["forms/no-submit"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["3.2.2"],
        primary_wcag: Some("3.2.2"),
        severity: Severity::Medium,
        help: "A form that collects input needs an explicit submit control.",
        help_de: de_text!(
            "Ein Formular, das Eingaben sammelt, braucht ein ausdrückliches Absende-Element."
        ),
    },
    Meta {
        ids: &["forms/redundant-entry"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["3.3.7"],
        primary_wcag: Some("3.3.7"),
        severity: Severity::Medium,
        help: "Information entered once is prefilled, autofillable or selectable when asked again.",
        help_de: de_text!(
            "Einmal Eingegebenes ist bei erneuter Abfrage vorbelegt, automatisch ausfüllbar oder auswählbar."
        ),
    },
    Meta {
        ids: &["context/on-input"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["3.2.2"],
        primary_wcag: Some("3.2.2"),
        severity: Severity::Medium,
        help: "Changing a selection must not submit, navigate or open a window by itself.",
        help_de: de_text!(
            "Eine Auswahl zu ändern darf nicht von selbst absenden, navigieren oder ein Fenster öffnen."
        ),
    },
    Meta {
        ids: &["context/on-focus", "context/autofocus"],
        tier: Tier::Structure,
        scope: Scope::Rendered,
        wcag: &["3.2.1"],
        primary_wcag: Some("3.2.1"),
        severity: Severity::High,
        help: "Receiving focus must not change the context.",
        help_de: de_text!("Der Fokus allein darf den Kontext nicht wechseln."),
    },
    Meta {
        ids: &["auth/captcha"],
        tier: Tier::Structure,
        scope: Scope::Rendered,
        wcag: &["3.3.8"],
        primary_wcag: Some("3.3.8"),
        severity: Severity::Medium,
        help: "A CAPTCHA in a sign-in form needs an alternative without a cognitive function test.",
        help_de: de_text!(
            "Ein Captcha im Anmeldeformular braucht eine Alternative ohne kognitiven Test."
        ),
    },
    Meta {
        ids: &["keyboard/click-handler-not-focusable"],
        tier: Tier::Structure,
        scope: Scope::Rendered,
        wcag: &["2.1.1"],
        primary_wcag: Some("2.1.1"),
        severity: Severity::High,
        help: "An element with a click handler must be a control: a <button> or <a href>, or a \
               role and tabindex with keyboard handling.",
        help_de: de_text!(
            "Ein Element mit Klick-Handler muss ein Bedienelement sein: <button> oder \
                  <a href>, oder Rolle und tabindex mit Tastaturbedienung."
        ),
    },
    Meta {
        ids: &["links/used-as-button"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::Low,
        help: "A link that triggers an action instead of navigating should be a <button>.",
        help_de: de_text!(
            "Ein Link, der eine Aktion auslöst statt zu navigieren, sollte ein <button> sein."
        ),
    },
    Meta {
        ids: &["navigation/location-missing"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["2.4.8"],
        primary_wcag: Some("2.4.8"),
        severity: Severity::Low,
        help: "Show users where they are: a breadcrumb trail or aria-current=\"page\" in the \
               navigation.",
        help_de: de_text!(
            "Zeigen, wo man sich befindet: ein Brotkrumenpfad oder aria-current=\"page\" in \
                  der Navigation."
        ),
    },
    Meta {
        ids: &["images/area-alt-missing"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["1.1.1"],
        primary_wcag: Some("1.1.1"),
        severity: Severity::High,
        help: "An image map <area> with href needs alt text naming its target.",
        help_de: de_text!("Ein <area> mit href braucht einen Alt-Text, der sein Ziel nennt."),
    },
    Meta {
        ids: &["images/input-alt-missing"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["1.1.1", "4.1.2"],
        primary_wcag: Some("1.1.1"),
        severity: Severity::High,
        help: "An <input type=\"image\"> needs alt text describing its action.",
        help_de: de_text!(
            "Ein <input type=\"image\"> braucht einen Alt-Text, der seine Aktion beschreibt."
        ),
    },
    Meta {
        ids: &["images/server-side-map"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["2.1.1"],
        primary_wcag: Some("2.1.1"),
        severity: Severity::Medium,
        help: "Do not use server-side image maps (ismap); use a client-side map or text links.",
        help_de: de_text!(
            "Keine serverseitigen Imagemaps (ismap); stattdessen eine clientseitige \
                  Imagemap oder Textlinks."
        ),
    },
    Meta {
        ids: &["objects/alt-missing"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["1.1.1"],
        primary_wcag: Some("1.1.1"),
        severity: Severity::High,
        help: "An <object> needs a text alternative: fallback content, aria-label or title.",
        help_de: de_text!(
            "Ein <object> braucht eine Textalternative: Ersatzinhalt, aria-label oder title."
        ),
    },
    Meta {
        ids: &["media/audio-autoplay"],
        tier: Tier::Structure,
        // Ton spielt auch, wenn das Element versteckt oder aus dem
        // Accessibility-Tree genommen ist (`hidden`, `aria-hidden`).
        scope: Scope::Markup,
        wcag: &["1.4.2"],
        primary_wcag: Some("1.4.2"),
        severity: Severity::Medium,
        help: "Audio that plays automatically must stop within three seconds or be pausable.",
        help_de: de_text!(
            "Selbststartender Ton muss nach drei Sekunden enden oder sich anhalten lassen."
        ),
    },
    Meta {
        ids: &["media/video-captions-missing"],
        tier: Tier::Structure,
        // Die Spuren (`<track>`) stehen nicht im Accessibility-Tree.
        scope: Scope::Markup,
        wcag: &["1.2.2"],
        primary_wcag: Some("1.2.2"),
        severity: Severity::Medium,
        help: "A video with speech needs captions.",
        help_de: de_text!("Ein Video mit Sprache braucht Untertitel."),
    },
    Meta {
        ids: &["viz/text-missing"],
        tier: Tier::Structure,
        scope: Scope::Markup,
        wcag: &["1.1.1"],
        primary_wcag: Some("1.1.1"),
        severity: Severity::High,
        help: "Every visualisation (figure[data-viz]) needs a non-empty text layer \
               [data-viz-text] with its statement.",
        help_de: de_text!(
            "Jede Visualisierung (figure[data-viz]) braucht eine nicht leere Textschicht \
                  [data-viz-text] mit ihrer Aussage."
        ),
    },
    Meta {
        ids: &["display/text-hidden"],
        tier: Tier::Structure,
        scope: Scope::Markup,
        wcag: &["1.1.1"],
        primary_wcag: Some("1.1.1"),
        severity: Severity::High,
        help: "Never put hidden, aria-hidden=\"true\" or inert on [data-viz-text] or its \
               ancestors; hide it visually instead.",
        help_de: de_text!(
            "Kein hidden, aria-hidden=\"true\" oder inert an [data-viz-text] oder seinen \
                  Vorfahren; die Schicht nur visuell ausblenden."
        ),
    },
    Meta {
        ids: &["viz/caption-missing"],
        tier: Tier::Structure,
        scope: Scope::Markup,
        wcag: &["1.1.1"],
        primary_wcag: Some("1.1.1"),
        severity: Severity::Low,
        help: "Every visualisation (figure[data-viz]) needs a <figcaption> that names it.",
        help_de: de_text!(
            "Jede Visualisierung (figure[data-viz]) braucht ein <figcaption>, das sie \
                  benennt."
        ),
    },
    Meta {
        ids: &["viz/static-missing"],
        tier: Tier::Structure,
        scope: Scope::Markup,
        wcag: &["2.2.2"],
        primary_wcag: Some("2.2.2"),
        severity: Severity::Medium,
        help: "A 3d or interactive visualisation needs a still image [data-viz-static] for calm \
               mode.",
        help_de: de_text!(
            "Eine 3D- oder interaktive Visualisierung braucht ein Standbild \
                  [data-viz-static] für den ruhigen Modus."
        ),
    },
    Meta {
        ids: &["viz/table-missing"],
        tier: Tier::Structure,
        scope: Scope::Markup,
        wcag: &["1.3.1"],
        primary_wcag: Some("1.3.1"),
        severity: Severity::Low,
        help: "A chart (data-viz=\"chart\") should give its values as a <table>.",
        help_de: de_text!(
            "Ein Diagramm (data-viz=\"chart\") sollte seine Werte als <table> angeben."
        ),
    },
    Meta {
        ids: &["display/toggle-missing"],
        tier: Tier::Structure,
        scope: Scope::Markup,
        wcag: &["2.2.2"],
        primary_wcag: Some("2.2.2"),
        severity: Severity::Medium,
        help: "A page with moving or operable visualisations needs a display-mode toggle \
               marked [data-display-toggle].",
        help_de: de_text!(
            "Eine Seite mit bewegten oder bedienbaren Visualisierungen braucht einen mit \
                  [data-display-toggle] markierten Umschalter für den Darstellungsmodus."
        ),
    },
    Meta {
        ids: &["display/init-missing"],
        tier: Tier::Structure,
        scope: Scope::Markup,
        wcag: &["2.2.2"],
        primary_wcag: Some("2.2.2"),
        severity: Severity::Low,
        help: "Set html[data-display] in a small blocking script in <head>, before <body>.",
        help_de: de_text!(
            "html[data-display] in einem kleinen blockierenden Skript in <head> setzen, vor \
                  <body>."
        ),
    },
    Meta {
        ids: &["tables/header-without-data", "tables/data-undetermined"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1"],
        primary_wcag: Some("1.3.1"),
        severity: Severity::High,
        help: "Header cells need data cells to label; a table of headers only labels nothing.",
        help_de: de_text!(
            "Kopfzellen brauchen Datenzellen, die sie beschriften; eine Tabelle nur aus \
                  Kopfzellen beschriftet nichts."
        ),
    },
    Meta {
        ids: &["tables/headers-attr-invalid"],
        tier: Tier::Structure,
        // Nur Zellen, die dargestellt und im Accessibility-Tree sind (ACT
        // a25f45: Tabelle sichtbar und im Baum); eine versteckte Tabelle
        // vermittelt in diesem Zustand keine Zuordnung.
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1"],
        primary_wcag: Some("1.3.1"),
        severity: Severity::High,
        help: "The headers attribute of a cell must list the ids of header cells in the same \
               table.",
        help_de: de_text!(
            "Das headers-Attribut einer Zelle muss die IDs von Kopfzellen derselben Tabelle \
                  nennen."
        ),
    },
    Meta {
        ids: &["document/lang-mismatch"],
        tier: Tier::Structure,
        scope: Scope::Markup,
        wcag: &["3.1.1"],
        primary_wcag: Some("3.1.1"),
        severity: Severity::Medium,
        help: "lang and xml:lang on <html> must name the same language.",
        help_de: de_text!("lang und xml:lang am <html>-Element müssen dieselbe Sprache nennen."),
    },
    Meta {
        ids: &["language/part-invalid"],
        tier: Tier::Structure,
        // Auch Text unter aria-hidden oder außerhalb des Bildschirms wird
        // gelesen oder gezeichnet (ACT de46e4, Failed Examples 4 und 5).
        scope: Scope::Rendered,
        wcag: &["3.1.2"],
        primary_wcag: Some("3.1.2"),
        severity: Severity::Medium,
        help: "The lang attribute of a passage must name a language as a valid BCP 47 tag.",
        help_de: de_text!(
            "Das lang-Attribut einer Passage muss eine Sprache als gültiges BCP-47-Kürzel \
                  nennen."
        ),
    },
    Meta {
        ids: &["language/part-unmarked", "language/part-undetermined"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["3.1.2"],
        primary_wcag: Some("3.1.2"),
        severity: Severity::Medium,
        help: "A passage in another language than the page needs its own lang attribute.",
        help_de: de_text!(
            "Eine Passage in einer anderen Sprache als die Seite braucht ein eigenes \
                  lang-Attribut."
        ),
    },
    Meta {
        ids: &["language/abbreviation-unexpanded"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["3.1.4"],
        primary_wcag: Some("3.1.4"),
        severity: Severity::Low,
        help: "Make the expansion of an abbreviation available, e.g. in the title of <abbr>.",
        help_de: de_text!(
            "Die Langform einer Abkürzung verfügbar machen, etwa im title von <abbr>."
        ),
    },
    Meta {
        ids: &["timing/meta-refresh"],
        tier: Tier::Structure,
        scope: Scope::Markup,
        wcag: &["2.2.1"],
        primary_wcag: Some("2.2.1"),
        severity: Severity::High,
        help: "Do not reload or redirect with a delayed <meta http-equiv=\"refresh\">; redirect \
               on the server or let users trigger it.",
        help_de: de_text!(
            "Nicht mit verzögertem <meta http-equiv=\"refresh\"> neu laden oder \
                  weiterleiten; serverseitig weiterleiten oder Nutzer auslösen lassen."
        ),
    },
    Meta {
        ids: &["timing/meta-refresh-enhanced"],
        tier: Tier::Structure,
        scope: Scope::Markup,
        wcag: &["2.2.4", "3.2.5"],
        primary_wcag: Some("2.2.4"),
        severity: Severity::Medium,
        help: "Do not reload or redirect with a delayed <meta http-equiv=\"refresh\"> at all, \
               not even after more than 20 hours (AAA, no exception; ACT bisz58).",
        help_de: de_text!(
            "Gar nicht mit verzögertem <meta http-equiv=\"refresh\"> neu laden oder \
                  weiterleiten, auch nicht nach mehr als 20 Stunden (AAA, ohne Ausnahme; ACT \
                  bisz58)."
        ),
    },
    Meta {
        ids: &["headings/section-without-heading"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["2.4.10"],
        primary_wcag: Some("2.4.10"),
        severity: Severity::Low,
        help: "Give articles and named sections a heading so users can find their content.",
        help_de: de_text!(
            "Artikeln und benannten Abschnitten eine Überschrift geben, damit man ihren \
                  Inhalt findet."
        ),
    },
    Meta {
        ids: &["aria/role-redundant"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &[],
        primary_wcag: None,
        severity: Severity::Low,
        help: "Do not set a role the element already has implicitly.",
        help_de: de_text!("Keine Rolle setzen, die das Element ohnehin implizit hat."),
    },
    Meta {
        ids: &["names/title-only"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["4.1.2"],
        primary_wcag: Some("4.1.2"),
        severity: Severity::Medium,
        help: "Do not rely on the title attribute as a control's only name.",
        help_de: de_text!(
            "Das title-Attribut nicht zum einzigen Namen eines Bedienelements machen."
        ),
    },
    Meta {
        ids: &["patterns/tooltip-unreferenced"],
        tier: Tier::Structure,
        scope: Scope::Markup,
        wcag: &[],
        primary_wcag: None,
        severity: Severity::Low,
        help: "Reference a role=\"tooltip\" from its trigger with aria-describedby.",
        help_de: de_text!(
            "Auf ein role=\"tooltip\" vom auslösenden Element aus mit aria-describedby \
                  verweisen."
        ),
    },
    Meta {
        ids: &["lists/visual-only"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1"],
        primary_wcag: Some("1.3.1"),
        severity: Severity::Medium,
        help: "Mark up a list as <ul> or <ol>, not with characters and line breaks.",
        help_de: de_text!(
            "Eine Liste als <ul> oder <ol> auszeichnen, nicht mit Zeichen und Zeilenumbrüchen."
        ),
    },
    Meta {
        ids: &["tables/header-empty"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1"],
        primary_wcag: Some("1.3.1"),
        severity: Severity::Medium,
        help: "A <th> needs text; an empty corner cell is a <td>.",
        help_de: de_text!("Ein <th> braucht Text; eine leere Eckzelle ist ein <td>."),
    },
    Meta {
        ids: &["motion/blink-element"],
        tier: Tier::Structure,
        scope: Scope::Rendered,
        wcag: &["2.2.2"],
        primary_wcag: Some("2.2.2"),
        severity: Severity::High,
        help: "Do not use <blink>; blinking text cannot be paused or stopped.",
        help_de: de_text!("Kein <blink> verwenden; blinkender Text lässt sich nicht anhalten."),
    },
    Meta {
        ids: &["language/direction-mismatch"],
        tier: Tier::Structure,
        scope: Scope::Rendered,
        wcag: &["1.3.2"],
        primary_wcag: Some("1.3.2"),
        severity: Severity::Medium,
        help: "Set dir=\"rtl\" for right-to-left languages and do not set dir=\"rtl\" on left-to-right text.",
        help_de: de_text!(
            "dir=\"rtl\" für Rechts-nach-links-Sprachen setzen und nicht für Links-nach-rechts-Text."
        ),
    },
    Meta {
        ids: &["document/lang-content-mismatch"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["3.1.1"],
        primary_wcag: Some("3.1.1"),
        severity: Severity::Medium,
        help: "The lang attribute on <html> should match the actual language of the page.",
        help_de: de_text!(
            "Das lang-Attribut an <html> muss zur tatsächlichen Sprache der Seite passen."
        ),
    },
    Meta {
        ids: &[
            "links/image-alt-duplicates-text",
            "links/adjacent-same-href",
            "links/invalid-href",
            "links/role-button",
        ],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["1.1.1", "2.1.1", "2.4.4", "4.1.2"],
        primary_wcag: Some("2.4.4"),
        severity: Severity::Medium,
        help: "Avoid duplicate image alt text in links, adjacent duplicate links, href=\"#\"/javascript: links, and unscripted role=\"button\" links.",
        help_de: de_text!(
            "Doppelten Bild-Alt-Text in Links, benachbarte identische Links, href=\"#\"/javascript:-Links und Links mit role=\"button\" ohne Leertasten-Handler vermeiden."
        ),
    },
    Meta {
        ids: &["media/audio-transcript-missing"],
        tier: Tier::Structure,
        scope: Scope::Rendered,
        wcag: &["1.2.1"],
        primary_wcag: Some("1.2.1"),
        severity: Severity::Medium,
        help: "Provide a text transcript for prerecorded audio content.",
        help_de: de_text!("Für aufgezeichnete Audioinhalte ein Texttranskript bereitstellen."),
    },
    Meta {
        ids: &["tables/complex-headers-unassociated"],
        tier: Tier::Structure,
        scope: Scope::AccessibilityTree,
        wcag: &["1.3.1"],
        primary_wcag: Some("1.3.1"),
        severity: Severity::Medium,
        help: "Associate complex multi-level table headers explicitly using scope or headers/id.",
        help_de: de_text!(
            "Mehrstufige Tabellenköpfe ausdrücklich über scope oder headers/id verknüpfen."
        ),
    },
];

/// Die Auswertungsfunktionen, in derselben Reihenfolge wie [`METAS`].
pub(crate) fn functions<D: Document>() -> [fn(&D, Locale, &mut Vec<Finding>); 70] {
    [
        lang,
        title,
        viewport,
        headings,
        images,
        form_labels,
        aria_roles,
        aria_references,
        aria_required_attributes,
        duplicate_ids,
        tabindex,
        hidden_focusable,
        list_structure,
        table_headers,
        landmarks,
        skip_link,
        crate::aria::attribute_names,
        crate::aria::attribute_values,
        crate::aria::presentation_conflict,
        crate::aria::presentational_children,
        crate::aria::owns_conflict,
        crate::aria::widgets,
        crate::aria::popover,
        crate::aria::inert_dialog,
        crate::checklist::checklist,
        crate::checklist::motion,
        crate::forms::autocomplete_invalid,
        crate::forms::error_unidentified,
        crate::forms::group_missing,
        crate::forms::no_submit,
        crate::forms::redundant_entry,
        crate::forms::on_input,
        crate::forms::on_focus,
        crate::forms::captcha,
        crate::links::click_handler,
        crate::links::used_as_button,
        crate::links::location,
        crate::media::area_alt,
        crate::media::input_alt,
        crate::media::server_side_map,
        crate::media::object_alt,
        crate::media::audio_autoplay,
        crate::media::video_captions,
        crate::viz::text,
        crate::viz::text_hidden,
        crate::viz::caption,
        crate::viz::static_layer,
        crate::viz::table,
        crate::viz::toggle,
        crate::viz::init,
        crate::tables::header_without_data,
        crate::tables::headers_attr,
        crate::document::lang_mismatch,
        crate::document::part_invalid,
        crate::document::part_unmarked,
        crate::document::abbreviations,
        crate::document::meta_refresh,
        crate::document::meta_refresh_enhanced,
        crate::document::section_without_heading,
        crate::roles::redundant,
        crate::roles::title_only,
        crate::roles::tooltip,
        visual_lists,
        crate::tables::header_empty,
        blink_element,
        crate::document::direction_mismatch,
        crate::document::lang_content_mismatch,
        crate::links::link_checks,
        crate::media::audio_transcript,
        crate::tables::complex_headers,
    ]
}

const _: () = assert!(METAS.len() == 70);

pub(crate) const RUN_METAS: [crate::registry::RunMeta; 70] = crate::registry::run_metas(METAS);

/// Alle Tier-1-Regeln.
pub fn rules<D: Document>() -> Vec<StructureRule<D>> {
    METAS
        .iter()
        .zip(functions::<D>())
        .map(|(meta, run)| StructureRule { meta: *meta, run })
        .collect()
}
