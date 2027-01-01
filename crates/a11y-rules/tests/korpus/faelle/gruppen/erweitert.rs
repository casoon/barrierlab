//! Gruppe „erweitert“: weitere WCAG-2.2-, HTML- und W3C-ACT-Regeln.

use super::super::{Fall, fail, na, negative, not_run, review};

pub fn cases() -> Vec<Fall> {
    let mut v = Vec::new();
    v.extend(images());
    v.extend(keyboard());
    v.extend(language());
    v.extend(links());
    v.extend(forms_and_buttons());
    v.extend(media_and_frames());
    v.extend(tables_and_markup());
    v.extend(stylesheets());
    v
}

fn images() -> Vec<Fall> {
    vec![
        fail(
            "images/presentation-with-alt",
            r#"<img src="x.png" role="presentation" alt="Decorative line">"#,
            "WCAG 1.1.1 / ARIA in HTML: role=presentation mit nicht leerem alt ist verboten",
        ),
        negative(
            "images/presentation-with-alt",
            r#"<img src="x.png" role="presentation" alt="">"#,
            "WCAG 1.1.1: leeres alt bei role=presentation",
        ),
        na(
            "images/presentation-with-alt",
            r#"<img src="x.png" alt="Diagramm">"#,
            "WCAG 1.1.1: Bild ohne Präsentationsrolle",
        ),
        review(
            "images/alt-title-mismatch",
            r#"<img src="x.png" alt="BBC" title="BBC homepage">"#,
            "WCAG 1.1.1: abweichende alt- und title-Texte",
        ),
        negative(
            "images/alt-title-mismatch",
            r#"<img src="x.png" alt="BBC" title="BBC">"#,
            "WCAG 1.1.1: identische alt- und title-Texte",
        ),
        na(
            "images/alt-title-mismatch",
            r#"<img src="x.png" alt="BBC">"#,
            "WCAG 1.1.1: kein title-Attribut",
        ),
    ]
}

fn keyboard() -> Vec<Fall> {
    vec![
        review(
            "keyboard/accesskey-used",
            r#"<a href="/home" accesskey="h">Home</a>"#,
            "WCAG 2.1.4: accesskey-Attribut kann mit Kürzeln kollidieren",
        ),
        negative(
            "keyboard/accesskey-used",
            r#"<a href="/home" accesskey="">Home</a>"#,
            "WCAG 2.1.4: leeres accesskey",
        ),
        na(
            "keyboard/accesskey-used",
            r#"<a href="/home">Home</a>"#,
            "WCAG 2.1.4: kein accesskey",
        ),
        fail(
            "keyboard/blur-trap",
            r#"<button onblur="setTimeout(() => this.focus(), 10)">Trap</button>"#,
            "ACT a1b64e / 80af7b, WCAG 2.1.2 F10: onblur ruft focus() ohne Tastatur-Ausstieg auf",
        ),
        review(
            "keyboard/blur-trap",
            r#"<button onblur="moveFocus()" onkeydown="escape(event)">Managed</button>"#,
            "ACT 80af7b, WCAG 2.1.2: onblur mit Tastatur-Handler bleibt Review",
        )
        .variant("mit Escape-Handler"),
        negative(
            "keyboard/blur-trap",
            r#"<button>Normal</button>"#,
            "ACT a1b64e: kein onblur-Handler",
        ),
        na(
            "keyboard/blur-trap",
            r#"<button disabled onblur="this.focus()">Disabled</button>"#,
            "ACT a1b64e: deaktiviertes Element ist nicht fokussierbar",
        ),
    ]
}

fn language() -> Vec<Fall> {
    vec![
        fail(
            "language/direction-mismatch",
            r#"<p lang="ar">مرحبا بالعالم</p>"#,
            "WCAG 1.3.2 H56: RTL-Sprache ohne dir=rtl",
        ),
        fail(
            "language/direction-mismatch",
            r#"<p dir="rtl" lang="en">Electronic visa waiver</p>"#,
            "WCAG 1.3.2: dir=rtl für LTR-Sprache",
        )
        .variant("dir=rtl an LTR-Sprache"),
        negative(
            "language/direction-mismatch",
            r#"<p lang="ar" dir="rtl">مرحبا بالعالم</p>"#,
            "WCAG 1.3.2 H56: RTL-Sprache mit dir=rtl",
        ),
        na(
            "language/direction-mismatch",
            r#"<p>Plain English paragraph</p>"#,
            "WCAG 1.3.2: kein Sprach- oder Richtungswechsel",
        ),
        review(
            "document/lang-content-mismatch",
            r#"<!DOCTYPE html><html lang="fr"><head><title>T</title></head><body><p>The government is responsible to Parliament and this page has enough words with the and for from your our text that is clearly not French at all.</p></body></html>"#,
            "WCAG 3.1.1: Seitensprache lang=fr passt nicht zum englischen Text",
        ),
        negative(
            "document/lang-content-mismatch",
            r#"<!DOCTYPE html><html lang="en"><head><title>T</title></head><body><p>The government is responsible to Parliament and this page has enough words with the and for from your our text that is clearly English.</p></body></html>"#,
            "WCAG 3.1.1: Seitensprache passt zum Text",
        ),
        na(
            "document/lang-content-mismatch",
            r#"<!DOCTYPE html><html lang="fr"><head><title>T</title></head><body><p>Short text.</p></body></html>"#,
            "WCAG 3.1.1: zu wenig Text für eine sichere Spracherkennung",
        ),
    ]
}

fn links() -> Vec<Fall> {
    vec![
        fail(
            "links/image-alt-duplicates-text",
            r#"<a href="/panda"><img src="p.jpg" alt="Red Panda"> Red Panda</a>"#,
            "WCAG 1.1.1 / 2.4.4 H2: Bild-alt wiederholt den Linktext",
        ),
        negative(
            "links/image-alt-duplicates-text",
            r#"<a href="/panda"><img src="p.jpg" alt=""> Red Panda</a>"#,
            "WCAG H2: dekoratives Bild im Textlink hat alt=\"\"",
        ),
        na(
            "links/image-alt-duplicates-text",
            r#"<a href="/panda">Red Panda</a>"#,
            "WCAG H2: Link ohne Bild",
        ),
        review(
            "links/adjacent-same-href",
            r#"<p><a href="/panda"><img src="p.jpg" alt="Panda"></a> <a href="/panda">Panda</a></p>"#,
            "WCAG 2.4.4 H2: benachbarte Links mit identischem Ziel",
        ),
        negative(
            "links/adjacent-same-href",
            r#"<p><a href="/panda">Panda</a> <a href="/bear">Bear</a></p>"#,
            "WCAG 2.4.4: verschiedene Linkziele",
        ),
        na(
            "links/adjacent-same-href",
            r#"<p><a href="/panda">Panda</a></p>"#,
            "WCAG 2.4.4: einzelner Link",
        ),
        review(
            "links/invalid-href",
            r##"<a href="#">Do something</a>"##,
            "WCAG 2.1.1 / 4.1.2: Link mit href=#",
        ),
        fail(
            "links/invalid-href",
            r#"<a href="javascript:alert(1)">Press</a>"#,
            "WCAG 2.1.1 / 4.1.2, F42: Link mit javascript:-URL",
        )
        .variant("javascript:"),
        negative(
            "links/invalid-href",
            r##"<a href="#main">Skip</a>"##,
            "WCAG 2.4.1: gültiger Fragmentlink",
        ),
        na(
            "links/invalid-href",
            r#"<button type="button">Do something</button>"#,
            "WCAG 4.1.2: echter Button",
        ),
        review(
            "links/role-button",
            r#"<a href="/next" role="button">Continue</a>"#,
            "WCAG 2.1.1 / 4.1.2: Link mit role=button ohne Leertasten-Handler",
        ),
        negative(
            "links/role-button",
            r#"<a href="/next" role="button" onkeydown="handle(event)">Continue</a>"#,
            "WCAG 2.1.1: Link mit role=button und Tastatur-Handler",
        ),
        na(
            "links/role-button",
            r#"<a href="/next">Continue</a>"#,
            "WCAG 4.1.2: normaler Link ohne role=button",
        ),
        review(
            "links/file-format-unannounced",
            r#"<a href="/guide.pdf">Dyslexia style guide</a>"#,
            "WCAG 2.4.4: PDF-Link ohne Formathinweis",
        ),
        negative(
            "links/file-format-unannounced",
            r#"<a href="/guide.pdf">Dyslexia style guide (PDF)</a>"#,
            "WCAG 2.4.4: PDF-Format im Linktext genannt",
        ),
        na(
            "links/file-format-unannounced",
            r#"<a href="/guide.html">Dyslexia style guide</a>"#,
            "WCAG 2.4.4: normaler HTML-Link",
        ),
    ]
}

fn forms_and_buttons() -> Vec<Fall> {
    vec![
        review(
            "buttons/generic-name",
            r#"<input type="image" src="go.png" alt="click">"#,
            "WCAG 2.4.6 / 1.1.1: nichtssagender Alt-Text am Grafik-Button",
        ),
        negative(
            "buttons/generic-name",
            r#"<input type="image" src="go.png" alt="Submit order">"#,
            "WCAG 2.4.6: beschreibender Button-Name",
        ),
        na(
            "buttons/generic-name",
            r#"<p>No buttons</p>"#,
            "WCAG 2.4.6: kein Button",
        ),
        review(
            "forms/duplicate-label",
            r#"<form><label>Name <input type="text"></label><label>Name <input type="text"></label></form>"#,
            "WCAG 2.4.6 / 3.3.2: doppelte Feldbezeichnung in derselben Gruppe",
        ),
        negative(
            "forms/duplicate-label",
            r#"<form><fieldset><legend>Billing</legend><label>Name <input type="text"></label></fieldset><fieldset><legend>Shipping</legend><label>Name <input type="text"></label></fieldset></form>"#,
            "WCAG 2.4.6: gleiche Beschriftung in getrennten Fieldsets",
        ),
        na(
            "forms/duplicate-label",
            r#"<p>No form controls</p>"#,
            "WCAG 2.4.6: keine Formularfelder",
        ),
    ]
}

fn media_and_frames() -> Vec<Fall> {
    vec![
        review(
            "media/audio-transcript-missing",
            r#"<audio controls src="speech.mp3"></audio>"#,
            "WCAG 1.2.1 / ACT 2eb176: Audio ohne Textspur",
        ),
        negative(
            "media/audio-transcript-missing",
            r#"<audio controls src="speech.mp3"><track kind="captions" src="c.vtt"></audio>"#,
            "WCAG 1.2.1: Audio mit Track",
        ),
        na(
            "media/audio-transcript-missing",
            r#"<audio src="speech.mp3"></audio>"#,
            "ACT 2eb176: Audio ohne controls/autoplay ist nicht abspielbar",
        ),
        fail(
            "frames/negative-tabindex-interactive",
            r#"<iframe tabindex="-1" srcdoc="<a href='/'>Home</a>"></iframe>"#,
            "ACT akn7bn / WCAG 2.1.1: iframe mit tabindex=-1 enthält fokussierbaren Link",
        ),
        negative(
            "frames/negative-tabindex-interactive",
            r#"<iframe tabindex="-1" srcdoc="<h1>Hello</h1>"></iframe>"#,
            "ACT akn7bn: iframe mit tabindex=-1 ohne interaktive Elemente",
        ),
        na(
            "frames/negative-tabindex-interactive",
            r#"<iframe tabindex="0" srcdoc="<a href='/'>Home</a>"></iframe>"#,
            "ACT akn7bn: iframe mit nicht-negativem tabindex",
        ),
        not_run(
            "frames/negative-tabindex-interactive",
            r#"<!DOCTYPE html><html lang="en" style="--unmeasured: frames"><head><title>T</title></head><body><iframe tabindex="-1" srcdoc="<a href='/'>Home</a>"></iframe></body></html>"#,
            "NotRun wenn Host Rahmeninhalte nicht untersucht",
        ),
    ]
}

fn tables_and_markup() -> Vec<Fall> {
    vec![
        fail(
            "tables/nested",
            r#"<table><tr><th>A</th></tr><tr><td><table><tr><th>B</th></tr><tr><td>1</td></tr></table></td></tr></table>"#,
            "WCAG 1.3.1: Datentabelle in Datentabelle verschachtelt",
        ),
        fail(
            "tables/nested",
            r#"<table><tr><th>A<table><tr><td>1</td></tr></table></th></tr></table>"#,
            "WCAG 1.3.1 / HTML: Tabelle in Tabellenkopf <th> verschachtelt",
        )
        .variant("in th"),
        review(
            "tables/nested",
            r#"<table><tr><td><table><tr><td>1</td></tr></table></td></tr></table>"#,
            "WCAG 1.3.1: Tabelle in kopfloser Tabelle (evtl. Layout)",
        )
        .variant("kopflose Außentabelle"),
        negative(
            "tables/nested",
            r#"<table><tr><th>A</th></tr><tr><td>1</td></tr></table>"#,
            "WCAG 1.3.1: flache Datentabelle",
        ),
        na(
            "tables/nested",
            r#"<p>No tables</p>"#,
            "WCAG 1.3.1: keine Tabelle",
        ),
        review(
            "tables/complex-headers-unassociated",
            r#"<table><tr><th>Road</th><th>Junction</th><th>Car</th></tr><tr><th>Regent St</th><th>Oxford St</th><td>307</td></tr></table>"#,
            "WCAG 1.3.1 H43: mehrstufige Zeilenköpfe ohne scope oder headers/id",
        ),
        negative(
            "tables/complex-headers-unassociated",
            r#"<table><tr><th scope="col">Road</th><th scope="col">Junction</th><th scope="col">Car</th></tr><tr><th scope="row">Regent St</th><th scope="row">Oxford St</th><td>307</td></tr></table>"#,
            "WCAG 1.3.1 H63: Kopfzellen mit scope",
        ),
        na(
            "tables/complex-headers-unassociated",
            r#"<table><tr><th>Name</th><td>Alice</td></tr></table>"#,
            "WCAG 1.3.1: einfache Tabelle mit nur einer Kopfzelle pro Zeile",
        ),
        fail(
            "motion/blink-element",
            r#"<blink>Warning</blink>"#,
            "WCAG 2.2.2 F47: blink-Element",
        ),
        negative(
            "motion/blink-element",
            r#"<strong>Warning</strong>"#,
            "WCAG 2.2.2: normales Element",
        ),
        na(
            "motion/blink-element",
            r#"<p>Static text</p>"#,
            "WCAG 2.2.2: kein blink-Element",
        ),
        fail(
            "markup/duplicate-attribute",
            r#"<img src="a.png" alt="" alt="Logo">"#,
            "ACT e6952f: doppeltes Attribut an einem Element",
        ),
        negative(
            "markup/duplicate-attribute",
            r#"<img src="a.png" alt="Logo">"#,
            "ACT e6952f: eindeutige Attribute",
        ),
        na(
            "markup/duplicate-attribute",
            r#"<p>Plain text</p>"#,
            "ACT e6952f: Element ohne Attribute",
        ),
        not_run(
            "markup/duplicate-attribute",
            r#"<!DOCTYPE html><html lang="en" style="--unmeasured: duplicates"><head><title>T</title></head><body><p>Text</p></body></html>"#,
            "NotRun ohne Parser-Fehlermeldungen",
        ),
    ]
}

fn stylesheets() -> Vec<Fall> {
    vec![
        review(
            "css/generated-content",
            r#"<style>#t::after { content: 'Pizza'; }</style><p id="t">Food: </p>"#,
            "WCAG 1.3.1 F87: inhaltlicher Text über CSS ::after",
        ),
        negative(
            "css/generated-content",
            r#"<style>.arrow::before { content: '>'; }</style><p class="arrow">Item</p>"#,
            "WCAG 1.3.1: einzelnes Symbol ist dekorativ",
        ),
        na(
            "css/generated-content",
            r#"<p>Plain text</p>"#,
            "WCAG 1.3.1: kein CSS-content",
        ),
        fail(
            "text/overflow-clipped",
            r#"<div style="overflow-y: hidden; height: 10px; font-size: 16px;">Clipped text here</div>"#,
            "ACT 59br37 / WCAG 1.4.4: feste Pixelhöhe kleiner als Schriftgröße bei overflow: hidden",
        ),
        review(
            "text/overflow-clipped",
            r#"<div style="overflow: hidden; height: 1.5em; font-size: 16px;">Long text that may clip on zoom</div>"#,
            "ACT 59br37 / WCAG 1.4.4: feste Höhe mit overflow: hidden",
        )
        .variant("feste em-Höhe"),
        negative(
            "text/overflow-clipped",
            r#"<div style="overflow: auto; height: 1.5em; font-size: 16px;">Scrollable text</div>"#,
            "ACT 59br37: overflow: auto schneidet nicht ab",
        ),
        na(
            "text/overflow-clipped",
            r#"<span style="position:absolute;width:1px;height:1px;overflow:hidden;">SR only</span>"#,
            "ACT 59br37: 1x1-px sr-only-Muster ausgenommen",
        ),
        review(
            "text/all-caps",
            r#"<style>.caps { text-transform: uppercase; }</style><p class="caps">This is a sufficiently long paragraph of text set in uppercase letters so that it clearly exceeds one hundred characters in length.</p>"#,
            "WCAG 1.4.8: langer Absatz in Versalien",
        ),
        negative(
            "text/all-caps",
            r#"<style>.caps { text-transform: uppercase; }</style><p class="caps">Short label</p>"#,
            "WCAG 1.4.8: kurzes Label in Versalien bleibt zulässig",
        ),
        na(
            "text/all-caps",
            r#"<p>Normal paragraph without uppercase styling.</p>"#,
            "WCAG 1.4.8: kein text-transform: uppercase",
        ),
        review(
            "text/italic-long",
            r#"<style>.it { font-style: italic; }</style><p class="it">This is a long paragraph rendered completely in italics to verify that lengthy italic passages exceeding one hundred and fifty characters are flagged for readability review.</p>"#,
            "WCAG 1.4.8: langer kursiver Absatz",
        ),
        negative(
            "text/italic-long",
            r#"<style>.it { font-style: italic; }</style><p class="it">Short italic caption.</p>"#,
            "WCAG 1.4.8: kurzer kursiver Text",
        ),
        na(
            "text/italic-long",
            r#"<p>Normal upright paragraph.</p>"#,
            "WCAG 1.4.8: kein font-style: italic",
        ),
        review(
            "text/small-font",
            r#"<style>.tiny { font-size: 8px; }</style><p class="tiny">Tiny text that is very hard to read</p>"#,
            "WCAG 1.4.4: sehr kleine Schriftgröße (< 10px)",
        ),
        negative(
            "text/small-font",
            r#"<style>.ok { font-size: 16px; }</style><p class="ok">Normal sized text</p>"#,
            "WCAG 1.4.4: normale Schriftgröße",
        ),
        na(
            "text/small-font",
            r#"<div>No paragraphs</div>"#,
            "WCAG 1.4.4: keine Absätze",
        ),
    ]
}
