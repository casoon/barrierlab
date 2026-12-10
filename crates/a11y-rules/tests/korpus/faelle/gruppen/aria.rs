//! Gruppe „aria“: ARIA-Attribute, Widgets, Popover, inert, Kontext und
//! Bestandteile (src/aria.rs) sowie überflüssige Rollen, title als einziger
//! Name und Tooltips (src/roles.rs).

use super::super::{Fall, fail, na, negative, review};

const ARIA12_ATTR: &str = "WAI-ARIA 1.2 §6.6 Definitions of States and Properties; ACT 5f99a7";
const ARIA12_VALUE: &str = "WAI-ARIA 1.2 §6.6/§6.7 Werttypen; ACT 6a7281";
const ARIA12_OWNS: &str = "WAI-ARIA 1.2 aria-owns: an element's ID MUST NOT be specified in more than one other element's aria-owns";
const ARIA12_TAB: &str =
    "WAI-ARIA 1.2 tab/tablist; Entscheidung REVIEW (docs/packages/a11y-rules.md, Widgets)";
const ARIA12_COMBO: &str =
    "WAI-ARIA 1.2 combobox: Authors MUST set aria-controls ... to the combobox popup";
const HTML_POPOVER: &str =
    "HTML Living Standard, popover target attributes (popovertarget → Element mit popover)";
const HTML_INERT: &str = "HTML Living Standard, inert attribute; WCAG 2.1.1, 4.1.2; Entscheidung FAIL nur für <dialog open> (docs/packages/a11y-rules.md)";
const ARIA12_ALLOWED: &str =
    "WAI-ARIA 1.2 Supported States and Properties je Rolle; ARIA in HTML §3.2; ACT 5c01ea";
const ARIA12_FORBIDDEN: &str =
    "WAI-ARIA 1.2 Prohibited States and Properties (Name From: prohibited); ACT 5c01ea";
const ARIA12_CONTEXT: &str = "WAI-ARIA 1.2 Required Context Role; ACT ff89c9";
const ARIA12_PRESENTATION: &str =
    "WAI-ARIA 1.2 Presentational Roles Conflict Resolution; HTML disabled: nicht fokussierbar";
const ARIA12_INVENTORY: &str = "WAI-ARIA 1.2 Required Owned Elements; ACT bc4a75 (leerer Behälter, aria-busy: kein Befund, docs/packages/a11y-rules.md)";
const ARIA_IN_HTML_ROLE: &str =
    "ARIA in HTML §2 (redundante Rollen: SHOULD NOT); Best Practice, auditmysite#779";
const TITLE_ONLY: &str = "WCAG 4.1.2, H65 (title ist gültige Namensquelle, deshalb REVIEW); accname 1.2 §4.3.2 Schritt 2I";
const TOOLTIP: &str = "WAI-ARIA 1.2 tooltip (referenced by aria-describedby); APG Tooltip Pattern; Best Practice, auditmysite#779";

pub fn cases() -> Vec<Fall> {
    vec![
        // --- aria/attribute-unknown -----------------------------------------
        fail(
            "aria/attribute-unknown",
            r#"<div aria-labeledby="a">Tippfehler</div><p id="a">A</p>"#,
            ARIA12_ATTR,
        )
        .variant("Tippfehler aria-labeledby")
        .count(1),
        fail(
            "aria/attribute-unknown",
            r#"<button aria-nonexistentattr="true">x</button>"#,
            ARIA12_ATTR,
        ),
        negative(
            "aria/attribute-unknown",
            r#"<div aria-labelledby="a">Richtig geschrieben</div><p id="a">A</p>
               <button aria-pressed="true">ok</button>"#,
            ARIA12_ATTR,
        ),
        negative(
            "aria/attribute-unknown",
            r#"<div aria-description="Beschreibung">ok</div>"#,
            "WAI-ARIA 1.3 (Entwurf) aria-description, in Browsern umgesetzt; kein Tippfehler",
        )
        .variant("ARIA-1.3-Attribut"),
        negative(
            "aria/attribute-unknown",
            r#"<div ARIA-LABEL="Groß">x</div><div data-aria-foo="1">y</div>"#,
            "HTML: Attributnamen ASCII-case-insensitive; data-* ist kein ARIA-Attribut",
        )
        .variant("Großschreibung, data-Präfix"),
        na(
            "aria/attribute-unknown",
            r#"<p class="x" id="y">Ohne ARIA</p>"#,
            ARIA12_ATTR,
        ),
        // --- aria/attribute-value-invalid -----------------------------------
        fail(
            "aria/attribute-value-invalid",
            r#"<button aria-expanded="maybe" aria-controls="p">Toggle</button><div id="p">P</div>"#,
            ARIA12_VALUE,
        )
        .variant("true/false/undefined")
        .count(1),
        fail(
            "aria/attribute-value-invalid",
            r#"<div role="heading" aria-level="2.5">Titel</div>"#,
            ARIA12_VALUE,
        )
        .variant("Ganzzahl mit Bruchteil"),
        fail(
            "aria/attribute-value-invalid",
            r#"<div role="slider" tabindex="0" aria-label="L" aria-valuenow="viel" aria-valuemin="0" aria-valuemax="10">s</div>"#,
            ARIA12_VALUE,
        )
        .variant("Zahl"),
        fail(
            "aria/attribute-value-invalid",
            r#"<div aria-live="polite" aria-relevant="additions everything">x</div>"#,
            ARIA12_VALUE,
        )
        .variant("Tokenliste mit fremdem Token"),
        fail(
            "aria/attribute-value-invalid",
            r#"<div role="checkbox" tabindex="0" aria-checked="yes">c</div>"#,
            ARIA12_VALUE,
        )
        .variant("Tristate"),
        negative(
            "aria/attribute-value-invalid",
            r#"<button aria-expanded="true" aria-haspopup="menu">a</button>
               <div role="checkbox" tabindex="0" aria-checked="mixed">b</div>
               <div role="slider" tabindex="0" aria-label="L" aria-valuenow="1e2" aria-valuemin="-5" aria-valuemax="200.5">c</div>
               <div aria-live="polite" aria-relevant="additions text">d</div>
               <div role="heading" aria-level="2">e</div>"#,
            ARIA12_VALUE,
        )
        .variant("gültige Werte aller Typen"),
        negative(
            "aria/attribute-value-invalid",
            r#"<button aria-pressed="">f</button><a href="/" aria-current="yes">g</a>
               <input aria-invalid="bogus" aria-label="h">"#,
            "WAI-ARIA 1.2 §6.2: leerer Wert wie fehlend; aria-current/aria-invalid: unbekannter Wert gilt als true",
        )
        .variant("leer, aria-current/aria-invalid"),
        fail(
            "aria/attribute-value-invalid",
            r#"<div role="textbox" aria-label="T" aria-invalid="true" aria-errormessage="f1 f2"></div><p id="f1">A</p><p id="f2">B</p>"#,
            "WAI-ARIA 1.2 aria-errormessage: Werttyp ID reference (genau eine ID); ACT 6a7281",
        )
        .variant("mehrere IDs in einem ID-Verweis"),
        fail(
            "aria/attribute-value-invalid",
            r#"<div role="scrollbar" aria-controls="fehlt" aria-valuenow="5"></div>"#,
            "WAI-ARIA 1.2 scrollbar: aria-controls erforderlich; ein erforderlicher Verweis zeigt auf ein vorhandenes Element (ACT 6a7281)",
        )
        .variant("erforderliches aria-controls ins Leere")
        .count(1),
        negative(
            "aria/attribute-value-invalid",
            r#"<div role="combobox" aria-label="C" aria-controls="spaeter" aria-expanded="false"></div>"#,
            "ACT 4e8ab6: das Popup einer eingeklappten Combobox darf erst beim Öffnen entstehen",
        )
        .variant("eingeklappte Combobox"),
        na(
            "aria/attribute-value-invalid",
            r#"<div aria-label="Name">x</div>"#,
            "Freie Zeichenkette ohne Wertebereich (WAI-ARIA 1.2 §6.7 string)",
        ),
        // --- aria/owns-conflict ---------------------------------------------
        fail(
            "aria/owns-conflict",
            r#"<div role="combobox" aria-expanded="false" aria-owns="liste" aria-label="A">a</div>
               <div role="combobox" aria-expanded="false" aria-owns="liste" aria-label="B">b</div>
               <div role="listbox" id="liste"><div role="option">o</div></div>"#,
            ARIA12_OWNS,
        )
        .count(1),
        negative(
            "aria/owns-conflict",
            r#"<div role="group" aria-owns="x y x">c</div><div id="x">x</div><div id="y">y</div>"#,
            ARIA12_OWNS,
        )
        .variant("dieselbe ID zweimal am selben Element"),
        negative(
            "aria/owns-conflict",
            r#"<div role="group" aria-owns="x">a</div><div role="group" aria-owns="y">b</div>
               <div id="x">x</div><div id="y">y</div>"#,
            ARIA12_OWNS,
        )
        .variant("verschiedene IDs"),
        negative(
            "aria/owns-conflict",
            r#"<div role="group" aria-owns="x">a</div><div id="x">x</div>
               <div><template shadowrootmode="open"><div role="group" aria-owns="x">b</div><div id="x">y</div></template></div>"#,
            "DOM: IDs gelten je Baumbereich (Shadow Root); WAI-ARIA 1.2 aria-owns",
        )
        .variant("gleiche ID in Shadow Root"),
        na(
            "aria/owns-conflict",
            r#"<div role="group">ohne aria-owns</div>"#,
            ARIA12_OWNS,
        ),
        // --- aria/tab-selected-missing --------------------------------------
        review(
            "aria/tab-selected-missing",
            r#"<div role="tablist" aria-label="T">
                 <div role="tab" tabindex="0" aria-controls="p">A</div>
                 <div role="tab" aria-selected="false">B</div>
               </div><div role="tabpanel" id="p">P</div>"#,
            ARIA12_TAB,
        )
        .count(1),
        negative(
            "aria/tab-selected-missing",
            r#"<div role="tablist" aria-label="T">
                 <div role="tab" tabindex="0" aria-selected="true">A</div>
                 <div role="tab">B</div>
               </div><div role="tabpanel">P</div>"#,
            ARIA12_TAB,
        )
        .variant("ein Tab gewählt, die übrigen mit Vorgabe false"),
        negative(
            "aria/tab-selected-missing",
            r#"<div role="tablist" aria-label="T" aria-multiselectable="true">
                 <div role="tab" tabindex="0">A</div><div role="tab">B</div>
               </div><div role="tabpanel">P</div>"#,
            "WAI-ARIA 1.2 tablist aria-multiselectable: keine Einzelauswahl vorgeschrieben",
        )
        .variant("aria-multiselectable"),
        na(
            "aria/tab-selected-missing",
            r#"<button>Kein Tab</button>"#,
            ARIA12_TAB,
        ),
        // --- aria/tabpanel-missing ------------------------------------------
        review(
            "aria/tabpanel-missing",
            r#"<div role="tablist" aria-label="Navigation">
                 <a role="tab" href="/a" aria-selected="true">A</a>
               </div>"#,
            ARIA12_TAB,
        )
        .count(1),
        negative(
            "aria/tabpanel-missing",
            r#"<div role="tablist" aria-label="T">
                 <div role="tab" tabindex="0" aria-selected="true" aria-controls="p">A</div>
               </div><section role="tabpanel" id="p">Inhalt</section>"#,
            ARIA12_TAB,
        ),
        na(
            "aria/tabpanel-missing",
            r#"<section role="tabpanel">Panel ohne Tabliste</section>"#,
            ARIA12_TAB,
        ),
        // --- aria/combobox-popup-missing ------------------------------------
        fail(
            "aria/combobox-popup-missing",
            r#"<div role="combobox" aria-expanded="true" aria-label="Frucht" tabindex="0"></div>"#,
            ARIA12_COMBO,
        )
        .count(1),
        fail(
            "aria/combobox-popup-missing",
            r#"<input role="combobox" aria-expanded="true" aria-controls="  " aria-label="Suche">"#,
            ARIA12_COMBO,
        )
        .variant("aria-controls nur Leerraum"),
        negative(
            "aria/combobox-popup-missing",
            r#"<input role="combobox" aria-expanded="true" aria-controls="lb" aria-label="Suche">
               <div role="listbox" id="lb"><div role="option">o</div></div>"#,
            ARIA12_COMBO,
        )
        .variant("aria-controls"),
        negative(
            "aria/combobox-popup-missing",
            r#"<div role="combobox" aria-expanded="true" aria-label="alt"><input aria-label="x"><div role="listbox"><div role="option">o</div></div></div>"#,
            "WAI-ARIA 1.1 combobox: Popup im eigenen Teilbaum",
        )
        .variant("ARIA-1.1-Muster, Popup enthalten"),
        negative(
            "aria/combobox-popup-missing",
            r#"<div role="combobox" aria-expanded="true" aria-owns="lb" aria-label="o"></div>
               <div role="listbox" id="lb"><div role="option">o</div></div>"#,
            "WAI-ARIA 1.1 combobox: Popup per aria-owns",
        )
        .variant("aria-owns"),
        negative(
            "aria/combobox-popup-missing",
            r#"<input role="combobox" aria-expanded="false" aria-label="zu">"#,
            "Mehrdeutig: WAI-ARIA 1.2 führt aria-controls als erforderlich, APG und ARIA-1.3-Entwurf verlangen den Verweis erst, wenn das Popup angezeigt wird (eingeklappt existiert es oft nicht). Regel folgt Letzterem.",
        )
        .variant("eingeklappt"),
        na(
            "aria/combobox-popup-missing",
            r#"<input type="text" aria-label="Kein Combobox">"#,
            ARIA12_COMBO,
        ),
        // --- popover/target-missing -----------------------------------------
        fail(
            "popover/target-missing",
            r#"<button popovertarget="weg">Öffnen</button>"#,
            HTML_POPOVER,
        )
        .count(1),
        fail(
            "popover/target-missing",
            r#"<button popovertarget="p">Öffnen</button>
               <div><template shadowrootmode="open"><div id="p" popover>P</div></template></div>"#,
            "HTML: popovertarget ist eine IDREF im selben Baum; DOM: Shadow Root ist eigener Bereich",
        )
        .variant("Ziel nur in fremder Shadow Root"),
        negative(
            "popover/target-missing",
            r#"<button popovertarget="p">Öffnen</button><div id="p" popover>Inhalt</div>"#,
            HTML_POPOVER,
        ),
        na(
            "popover/target-missing",
            r#"<button>Ohne Popover</button><div id="p" popover>Inhalt</div>"#,
            HTML_POPOVER,
        ),
        // --- popover/target-invalid -----------------------------------------
        fail(
            "popover/target-invalid",
            r#"<button popovertarget="p">Öffnen</button><div id="p">Kein Popover</div>"#,
            HTML_POPOVER,
        )
        .count(1),
        negative(
            "popover/target-invalid",
            r#"<button popovertarget="p">Öffnen</button><div id="p" popover="manual">Inhalt</div>"#,
            HTML_POPOVER,
        )
        .variant("popover=manual"),
        na(
            "popover/target-invalid",
            r#"<div id="p">Ohne Auslöser</div>"#,
            HTML_POPOVER,
        ),
        // --- inert/dialog-inert ---------------------------------------------
        fail(
            "inert/dialog-inert",
            r#"<dialog open inert aria-label="D"><button>OK</button></dialog>"#,
            HTML_INERT,
        )
        .count(1),
        fail(
            "inert/dialog-inert",
            r#"<div inert><dialog open aria-label="D"><button>OK</button></dialog></div>"#,
            HTML_INERT,
        )
        .variant("inert am Vorfahren"),
        negative(
            "inert/dialog-inert",
            r#"<div role="dialog" aria-label="D" inert><button>OK</button></div>"#,
            "HTML inert: ein inertes role=dialog ist der Ruhezustand eines Overlays (astro-post-audit#149)",
        ),
        negative(
            "inert/dialog-inert",
            r#"<dialog aria-label="D" inert><button>OK</button></dialog>"#,
            "HTML inert: ein geschlossenes <dialog> darf inert sein (astro-post-audit#149)",
        ),
        negative(
            "inert/dialog-inert",
            r#"<dialog open aria-label="D"><button>OK</button></dialog><main inert><p>Hintergrund</p></main>"#,
            "HTML inert: der Hintergrund eines modalen Dialogs ist richtig inert",
        ),
        negative(
            "inert/dialog-inert",
            r#"<div role="dialog" aria-label="D" inert hidden><button>OK</button></div>"#,
            "HTML hidden: nicht dargestellt, kein sichtbarer, unbedienbarer Dialog",
        )
        .variant("versteckt per hidden"),
        na(
            "inert/dialog-inert",
            r#"<div inert><p>Kein Dialog</p></div>"#,
            HTML_INERT,
        ),
        // --- aria/attribute-not-allowed -------------------------------------
        fail(
            "aria/attribute-not-allowed",
            r#"<div role="img" aria-label="Icon" aria-checked="true">I</div>"#,
            ARIA12_ALLOWED,
        )
        .variant("ARIA-Rolle")
        .count(1),
        fail(
            "aria/attribute-not-allowed",
            r#"<div aria-expanded="false">Akkordeon aus div</div>"#,
            ARIA12_ALLOWED,
        )
        .variant("implizite Rolle generic"),
        fail(
            "aria/attribute-not-allowed",
            r#"<input type="checkbox" aria-checked="true" aria-label="a">"#,
            "ARIA in HTML §3.2: Authors MUST NOT use aria-checked on input type=checkbox",
        )
        .variant("nativ: aria-checked an Checkbox"),
        fail(
            "aria/attribute-not-allowed",
            r#"<button disabled aria-disabled="false">d</button>"#,
            "ARIA in HTML §3.2: aria-disabled=false widerspricht disabled",
        )
        .variant("nativ: aria-disabled=false bei disabled"),
        negative(
            "aria/attribute-not-allowed",
            r#"<div role="checkbox" tabindex="0" aria-checked="true" aria-label="c">c</div>
               <button aria-expanded="false">Akkordeon</button>
               <button disabled aria-disabled="true">e</button>"#,
            ARIA12_ALLOWED,
        ),
        fail(
            "aria/attribute-not-allowed",
            r#"<div role="img" aria-label="Icon" aria-checked="">I</div>"#,
            "ACT 5c01ea: auch ein leeres Attribut ist angegeben; WAI-ARIA 1.2 img unterstützt aria-checked nicht",
        )
        .variant("leerer Wert"),
        fail(
            "aria/attribute-not-allowed",
            r#"<video src="v.mp4" controls aria-orientation="horizontal"></video>"#,
            "ARIA in HTML: video ohne Rolle, nur globale aria-*; ACT 5c01ea",
        )
        .variant("Element ohne Rolle"),
        negative(
            "aria/attribute-not-allowed",
            r#"<button role="none" aria-pressed="false">B</button>"#,
            ARIA12_PRESENTATION,
        )
        .variant("role=none am fokussierbaren Button"),
        negative(
            "aria/attribute-prohibited",
            r#"<span role="none" aria-label="">x</span>"#,
            "WAI-ARIA 1.2 §6.2: ein leerer Name stiftet nichts; Verbot betrifft nur einen wirksamen Wert",
        )
        .variant("leerer Name"),
        na(
            "aria/attribute-not-allowed",
            r#"<div aria-hidden="true"><div role="img" aria-checked="true">I</div></div>"#,
            "ACT 5c01ea: gilt nur für Elemente im Accessibility-Tree",
        )
        .variant("unter aria-hidden"),
        na(
            "aria/attribute-not-allowed",
            r#"<p>Ohne ARIA</p>"#,
            ARIA12_ALLOWED,
        ),
        // --- aria/attribute-prohibited --------------------------------------
        fail(
            "aria/attribute-prohibited",
            r#"<div aria-label="Kein Name erlaubt">x</div>"#,
            ARIA12_FORBIDDEN,
        )
        .variant("implizit generic")
        .count(1),
        fail(
            "aria/attribute-prohibited",
            r#"<span role="presentation" aria-label="Redundant">Deko</span>"#,
            ARIA12_FORBIDDEN,
        )
        .variant("role=presentation"),
        fail(
            "aria/attribute-prohibited",
            r#"<p aria-labelledby="x">Absatz</p><span id="x">X</span>"#,
            ARIA12_FORBIDDEN,
        )
        .variant("paragraph, aria-labelledby"),
        negative(
            "aria/attribute-prohibited",
            r#"<div role="region" aria-label="Bereich">x</div><nav aria-label="Haupt"><a href="/">A</a></nav>"#,
            "WAI-ARIA 1.2 region/navigation: Name from author erlaubt",
        ),
        na(
            "aria/attribute-prohibited",
            r#"<div class="x">kein ARIA</div>"#,
            ARIA12_FORBIDDEN,
        ),
        // --- aria/required-parent-missing -----------------------------------
        fail(
            "aria/required-parent-missing",
            r#"<div role="tab" tabindex="0">Verwaist</div>"#,
            ARIA12_CONTEXT,
        )
        .count(1),
        fail(
            "aria/required-parent-missing",
            r##"<ul role="tablist"><li><a role="tab" href="#x" aria-selected="true">X</a></li></ul><div role="tabpanel" id="x">X</div>"##,
            "ARIA in HTML: li in ul ist listitem; WAI-ARIA 1.2 tab braucht tablist (auditmysite#715)",
        )
        .variant("li dazwischen"),
        fail(
            "aria/required-parent-missing",
            r#"<div role="listitem">Allein</div>"#,
            ARIA12_CONTEXT,
        )
        .variant("verwaister listitem"),
        fail(
            "aria/required-parent-missing",
            r#"<div role="list"><div role="note"><div role="listitem">A</div></div></div>"#,
            "WAI-ARIA 1.2 listitem: Required Context Role list; der Elternknoten im Accessibility-Tree zählt (ACT ff89c9)",
        )
        .variant("listitem unter fremder Rolle"),
        fail(
            "aria/required-parent-missing",
            r#"<div role="list"><div aria-live="polite"><div role="listitem">A</div></div></div>"#,
            "WAI-ARIA 1.2: generic mit globalem Attribut steht im Accessibility-Tree (ACT ff89c9)",
        )
        .variant("generic mit globalem Attribut"),
        negative(
            "aria/required-parent-missing",
            r#"<div role="tablist" aria-label="T"><span><div role="tab" tabindex="0" aria-selected="true">A</div></span></div><div role="tabpanel">P</div>"#,
            "WAI-ARIA 1.2: generic-Zwischenknoten werden übersprungen",
        )
        .variant("durch generic hindurch"),
        negative(
            "aria/required-parent-missing",
            r#"<div role="tablist" aria-label="T" aria-owns="t1"></div><div role="tab" id="t1" tabindex="0" aria-selected="true">A</div><div role="tabpanel">P</div>"#,
            "WAI-ARIA 1.2: contained in, or owned by (aria-owns)",
        )
        .variant("aria-owns"),
        negative(
            "aria/required-parent-missing",
            r##"<ul role="tablist"><li role="presentation"><a role="tab" href="#x" aria-selected="true">X</a></li></ul><div role="tabpanel" id="x">X</div>"##,
            "WAI-ARIA 1.2 presentation: li ist durchlässig",
        )
        .variant("li role=presentation"),
        negative(
            "aria/required-parent-missing",
            r#"<div role="tablist" aria-label="T"><template shadowrootmode="open"><div role="tab" tabindex="0" aria-selected="true">A</div></template></div><div role="tabpanel">P</div>"#,
            "DOM flat tree: Shadow-Inhalt steht unter seinem Host",
        )
        .variant("Shadow DOM"),
        na(
            "aria/required-parent-missing",
            r#"<div aria-hidden="true"><div role="tab">Versteckt</div></div><p>Text</p>"#,
            "ACT ff89c9: gilt nur für Elemente im Accessibility-Tree",
        )
        .variant("unter aria-hidden"),
        na(
            "aria/required-parent-missing",
            r#"<button>Ohne Kontextrolle</button>"#,
            ARIA12_CONTEXT,
        ),
        // --- aria/required-children-missing ---------------------------------
        fail(
            "aria/required-children-missing",
            r#"<div role="tablist" aria-label="T"><div role="button" tabindex="0">A</div></div>"#,
            ARIA12_INVENTORY,
        )
        .count(1),
        fail(
            "aria/required-children-missing",
            r#"<div role="table" aria-label="Kunden"><div role="caption">Kunden</div></div>"#,
            ARIA12_INVENTORY,
        )
        .variant("Tabelle nur mit Beschriftung"),
        fail(
            "aria/required-children-missing",
            r#"<div role="list"><span>Nur Text</span></div>"#,
            "WAI-ARIA 1.2 Required Owned Elements: any element that will be owned; Text ist kein listitem (ACT bc4a75)",
        )
        .variant("nur Text"),
        fail(
            "aria/required-children-missing",
            r#"<div role="list"><div role="listitem">A</div><div role="button" tabindex="0">B</div></div>"#,
            "WAI-ARIA 1.2 Required Owned Elements: any element that will be owned (ACT bc4a75)",
        )
        .variant("fremde Rolle neben listitem"),
        fail(
            "aria/required-children-missing",
            r#"<div role="menu"><div role="group"><div role="menuitem">A</div><div role="treeitem">B</div></div></div>"#,
            "WAI-ARIA 1.2 Required Owned Elements: auch die Gruppe besitzt nur erlaubte Rollen (ACT bc4a75)",
        )
        .variant("Gruppe mit fremder Rolle"),
        negative(
            "aria/required-children-missing",
            r#"<div role="list"><div role="listitem">A</div><div role="group"><div role="listitem">B</div></div></div>
               <div role="menu"><div role="menuitem">A</div><div role="separator"></div><div role="menuitem">B</div></div>"#,
            "WAI-ARIA 1.2 listitem: Kontext group; separator im Menü (APG Menu); ACT bc4a75",
        )
        .variant("Gruppe, Trenner"),
        negative(
            "aria/required-children-missing",
            r#"<div role="listbox" aria-label="L"><div role="group" aria-labelledby="g"><div role="presentation" id="g">Obst</div><div role="option">Apfel</div></div></div>"#,
            "APG Listbox mit Gruppen: Beschriftung der Gruppe als Text in der Gruppe",
        )
        .variant("Gruppenbeschriftung"),
        negative(
            "aria/required-children-missing",
            r#"<div role="listbox" aria-label="L"><div role="group"><div role="option">o</div></div></div>
               <div role="list"><span><div role="listitem">x</div></span></div>"#,
            ARIA12_INVENTORY,
        ),
        negative(
            "aria/required-children-missing",
            r#"<div role="listbox" aria-label="L" aria-owns="o1"></div><div role="option" id="o1">o</div>"#,
            "WAI-ARIA 1.2 Required Owned Elements: contain or own (aria-owns)",
        )
        .variant("aria-owns"),
        negative(
            "aria/required-children-missing",
            r#"<div role="listbox" aria-busy="true" aria-label="lädt"><p>Lädt …</p></div>"#,
            "WAI-ARIA 1.2 aria-busy: Bestandteile dürfen während des Ladens fehlen",
        )
        .variant("aria-busy"),
        negative(
            "aria/required-children-missing",
            r#"<div role="tablist" aria-label="leer"></div>"#,
            ARIA12_INVENTORY,
        )
        .variant("leer"),
        na(
            "aria/required-children-missing",
            r#"<table><tbody><tr><td>nativ</td></tr></tbody></table><ul><li>nativ</li></ul>"#,
            "Native Tabellen und Listen: Bestandteile durch HTML gegeben (auditmysite#659)",
        ),
        // --- Presentational Roles Conflict Resolution ----------------------
        na(
            "buttons/name-missing",
            r#"<button role="none" disabled></button>"#,
            ARIA12_PRESENTATION,
        )
        .variant("deaktiviert, role=none"),
        na(
            "forms/label-missing",
            r#"<select role="none" disabled><option>a</option></select>"#,
            ARIA12_PRESENTATION,
        )
        .variant("deaktiviert, role=none"),
        na(
            "tables/headers-attr-invalid",
            r#"<table role="presentation"><tr><td id="k">K</td></tr><tr><td headers="k">1</td></tr></table>"#,
            "WAI-ARIA 1.2 presentation: Zellen erben die Rolle; ACT a25f45",
        )
        .variant("Tabelle role=presentation"),
        fail(
            "buttons/name-missing",
            r#"<button role="none"></button>"#,
            ARIA12_PRESENTATION,
        )
        .variant("fokussierbar, role=none gilt nicht"),
        // --- aria/role-redundant --------------------------------------------
        review(
            "aria/role-redundant",
            r#"<button type="button" role="button">Senden</button>"#,
            ARIA_IN_HTML_ROLE,
        )
        .count(1),
        review(
            "aria/role-redundant",
            r#"<a href="/" role="link">Start</a>"#,
            ARIA_IN_HTML_ROLE,
        )
        .variant("a mit href"),
        negative(
            "aria/role-redundant",
            r#"<a role="link" tabindex="0">ohne href</a>
               <img src="a.png" alt="" role="img">
               <input type="text" list="l" role="textbox" aria-label="x"><datalist id="l"></datalist>"#,
            "HTML-AAM: a ohne href ist generic, img alt=\"\" presentation, input mit list combobox",
        )
        .variant("Rolle weicht von der impliziten ab"),
        negative(
            "aria/role-redundant",
            r#"<ul role="list" style="list-style-type:none"><li role="listitem">a</li></ul>"#,
            "WebKit entfernt Listensemantik bei list-style none; role=list ist Abhilfe (auditmysite#644)",
        )
        .variant("ul role=list, li role=listitem"),
        na(
            "aria/role-redundant",
            r#"<button>Ohne role</button>"#,
            ARIA_IN_HTML_ROLE,
        ),
        // --- names/title-only -----------------------------------------------
        review(
            "names/title-only",
            r#"<a href="/" title="Startseite"><img src="h.png" alt=""></a>"#,
            TITLE_ONLY,
        )
        .count(1),
        review(
            "names/title-only",
            r#"<button title="Schließen"><span aria-hidden="true">×</span></button>"#,
            "accname 1.2 Schritt 2A: aria-hidden-Inhalt zählt nicht; Name nur aus title",
        )
        .variant("Text nur unter aria-hidden"),
        review(
            "names/title-only",
            r#"<input type="checkbox" title="Zustimmen">"#,
            TITLE_ONLY,
        )
        .variant("Checkbox ohne label"),
        negative(
            "names/title-only",
            r#"<button title="Speichern">Speichern</button>
               <button title="x" aria-label="Suchen"></button>
               <a href="/" title="Start"><img src="h.png" alt="Start"></a>"#,
            "accname 1.2: Inhalt, aria-label und alt gehen title vor",
        )
        .variant("Inhalt, aria-label, alt"),
        negative(
            "names/title-only",
            r#"<input type="checkbox" id="c" title="Zustimmen"><label for="c">Ich stimme zu</label>
               <label><input type="radio" name="r" title="A"> Option A</label>
               <input type="submit" title="Senden">"#,
            "HTML-AAM: label-Element benennt; submit hat Vorgabenamen",
        )
        .variant("label for, umschließendes label, submit"),
        na(
            "names/title-only",
            r#"<button>Ohne title</button><p title="Hinweis">Kein Bedienelement</p>"#,
            TITLE_ONLY,
        ),
        // --- patterns/tooltip-unreferenced ----------------------------------
        review(
            "patterns/tooltip-unreferenced",
            r#"<div role="tooltip" id="orphan-tip">Hilfe</div>"#,
            TOOLTIP,
        )
        .count(1),
        review(
            "patterns/tooltip-unreferenced",
            r#"<div role="tooltip" id="tip" hidden>Hilfe</div>"#,
            "Versteckte Tooltips erscheinen erst beim Überfahren; APG Tooltip",
        )
        .variant("versteckt"),
        review(
            "patterns/tooltip-unreferenced",
            r#"<button aria-describedby="tip">?</button>
               <div><template shadowrootmode="open"><div role="tooltip" id="tip">Hilfe</div></template></div>"#,
            "DOM: IDREFs gelten nur im eigenen Baumbereich",
        )
        .variant("Verweis über die Shadow-Grenze"),
        negative(
            "patterns/tooltip-unreferenced",
            r#"<button aria-describedby="tip">?</button><div role="tooltip" id="tip">Hilfe</div>"#,
            TOOLTIP,
        )
        .variant("aria-describedby"),
        negative(
            "patterns/tooltip-unreferenced",
            r#"<button aria-labelledby="tip"><svg aria-hidden="true"></svg></button><div role="tooltip" id="tip">Löschen</div>"#,
            "accname 1.2: aria-labelledby macht den Tooltip zum Namen, er wird angesagt",
        )
        .variant("aria-labelledby"),
        // --- aria/presentation-conflict
        fail(
            "aria/presentation-conflict",
            r#"<nav role="presentation" aria-label="global"><a href="/">ACT rules</a></nav>"#,
            "WAI-ARIA 1.2 Presentational Roles Conflict Resolution; ACT 46ca7f",
        ),
        fail(
            "aria/presentation-conflict",
            r#"<img src="a.png" alt="" aria-labelledby="l"><span hidden id="l">W3C logo</span>"#,
            "HTML-AAM: img mit alt=\"\" hat die Rolle presentation; ACT 46ca7f",
        )
        .variant("img alt=\"\" mit aria-labelledby"),
        fail(
            "aria/presentation-conflict",
            r#"<span role="none" tabindex="0">Mehr</span>"#,
            "WAI-ARIA 1.2: fokussierbar hebt presentation auf",
        )
        .variant("fokussierbar"),
        negative(
            "aria/presentation-conflict",
            r#"<img src="a.png" role="presentation" alt="W3C logo">"#,
            "ACT 46ca7f: alt ist kein globales ARIA-Attribut",
        ),
        negative(
            "aria/presentation-conflict",
            r#"<nav role="presentation"><a href="/" aria-label="ACT rules">ACT rules</a></nav>"#,
            "ACT 46ca7f: das Attribut am Kind zählt nicht",
        )
        .variant("Attribut am Kind"),
        na(
            "aria/presentation-conflict",
            r#"<img src="a.png" aria-label="W3C logo">"#,
            "ACT 46ca7f: nicht als schmückend ausgezeichnet",
        ),
        na(
            "aria/presentation-conflict",
            r#"<img src="a.png" alt="" hidden aria-label="x">"#,
            "ACT 46ca7f: nicht im Accessibility-Tree",
        )
        .variant("hidden"),
        // --- aria/presentational-children-focusable
        fail(
            "aria/presentational-children-focusable",
            r#"<button>Save <span role="button" tabindex="0" aria-label="save options">▼</span></button>"#,
            "WAI-ARIA 1.2 Children Presentational: True; ACT 307n5z",
        ),
        fail(
            "aria/presentational-children-focusable",
            r#"<ul role="menu"><li role="menuitemcheckbox" aria-checked="true"><input type="checkbox" checked> Sort</li></ul>"#,
            "ACT 307n5z: Eingabefeld in einem menuitemcheckbox",
        )
        .variant("explizite Rolle"),
        negative(
            "aria/presentational-children-focusable",
            r#"<ul role="menu"><li role="menuitemcheckbox" aria-checked="true"><input type="checkbox" role="none" disabled checked> Sort</li></ul>"#,
            "ACT 307n5z: deaktiviert ist nicht fokussierbar",
        ),
        negative(
            "aria/presentational-children-focusable",
            r#"<button>Save</button><button aria-label="save options">▼</button>"#,
            "ACT 307n5z: Geschwister statt Kind",
        )
        .variant("Geschwister"),
        na(
            "aria/presentational-children-focusable",
            r#"<a href="/">W3C Website</a>"#,
            "ACT 307n5z: keine Rolle mit präsentationalen Kindern",
        ),
        na(
            "patterns/tooltip-unreferenced",
            r#"<div role="note" id="n">Kein Tooltip</div>"#,
            TOOLTIP,
        ),
    ]
}
