//! Gruppe „darstellung“: Kontrast (`rendering.rs`), Heuristiken
//! (`heuristics.rs`) und gemessene Darstellungsregeln (`presentation.rs`).
//!
//! Die Farbpaare an den Schwellen sind nachgerechnet (relative Leuchtdichte
//! nach WCAG 2.2, Grautöne):
//!
//! | Paar (Text auf Grund) | Verhältnis |
//! |---|---|
//! | `#6d6d6d` auf `#efefef` | 4,49995:1 |
//! | `#282828` auf `#8e8e8e` | 4,50017:1 |
//! | `#1b1b1b` auf `#666666` | 2,99980:1 |
//! | `#242424` auf `#6d6d6d` | 3,000004:1 |
//! | `#313131` auf `#bebebe` | 6,99905:1 |
//! | `#2a2a2a` auf `#b5b5b5` | 7,00005:1 |

use super::super::{Fall, fail, na, negative, not_run, review, untested};

const U143: &str = "WCAG 2.2 SC 1.4.3 (4.5:1, large text 3:1); Understanding 1.4.3: ratios are not rounded, 4.499:1 does not meet 4.5:1";
const U146: &str =
    "WCAG 2.2 SC 1.4.6 (7:1, large text 4.5:1); Understanding 1.4.6: ratios are not rounded";
const U1411: &str = "WCAG 2.2 SC 1.4.11: visual information needed to identify a UI component needs 3:1 against adjacent colors; Understanding 1.4.11";
const U258: &str = "WCAG 2.2 SC 2.5.8: targets at least 24x24 CSS px, or a 24 px circle on the target does not intersect another target or another undersized target's circle; exceptions inline and equivalent";
const U255: &str =
    "WCAG 2.2 SC 2.5.5 (AAA): targets at least 44x44 CSS px; exceptions inline and equivalent";

pub fn cases() -> Vec<Fall> {
    let mut v = Vec::new();
    v.extend(contrast());
    v.extend(control());
    v.extend(order());
    v.extend(motion());
    v.extend(long_motion());
    v.extend(reflow());
    v.extend(only_pointer());
    v.extend(covered());
    v.extend(targets());
    v.extend(targets_enhanced());
    v.extend(focus());
    v.extend(lists());
    v.extend(links());
    v.extend(scroll_area());
    v.extend(css_image());
    v.extend(visual_headings());
    v
}

fn contrast() -> Vec<Fall> {
    let ti = "contrast/text-insufficient";
    let tu = "contrast/text-undetermined";
    let te = "contrast/text-enhanced";
    vec![
        // --- 1.4.3 ---
        fail(ti, r#"<p style="color:#6d6d6d;background-color:#efefef">Opening hours</p>"#, U143)
            .variant("Grenze: 4,49995:1, normaler Text; Regression: keine Rundungstoleranz")
            .count(1),
        negative(ti, r#"<p style="color:#282828;background-color:#8e8e8e">Opening hours</p>"#, U143)
            .variant("Grenze: 4,50017:1, normaler Text"),
        fail(ti, r#"<p style="font-size:24px;color:#1b1b1b;background-color:#666666">Opening hours</p>"#, U143)
            .variant("Grenze: 2,9998:1, großer Text 24 px"),
        negative(ti, r#"<p style="font-size:24px;color:#242424;background-color:#6d6d6d">Opening hours</p>"#, U143)
            .variant("Grenze: 3,000004:1, großer Text 24 px"),
        fail(ti, r#"<p style="font-size:23.9px;color:#242424;background-color:#6d6d6d">Opening hours</p>"#,
            "WCAG 2.2 1.4.3 and definition 'large scale': at least 18 pt (24 px) or 14 pt bold; 23.9 px regular is normal text and needs 4.5:1")
            .variant("Grenze: 23,9 px ist kein großer Text"),
        negative(ti, r#"<p style="font-size:14pt;font-weight:bold;color:#242424;background-color:#6d6d6d">Opening hours</p>"#,
            "WCAG 2.2 definition 'large scale': 14 pt bold counts as large text, 3:1 suffices")
            .variant("Grenze: 14 pt fett ist großer Text"),
        fail(ti, r#"<p style="font-size:14pt;color:#242424;background-color:#6d6d6d">Opening hours</p>"#,
            "WCAG 2.2 definition 'large scale': 14 pt regular is not large text")
            .variant("14 pt normal ist kein großer Text"),
        fail(ti, r#"<p aria-hidden="true" style="color:#777777;background-color:#888888">Decorative caption</p>"#,
            "WCAG 2.2 1.4.3 applies to the visual presentation of text; aria-hidden does not remove it from view")
            .variant("aria-hidden, aber sichtbar"),
        negative(ti, r#"<a href="/a" style="color:#000000;background-color:#ffffff">Accessibility</a><span aria-hidden="true" style="color:#eeeeee;background-color:#ffffff">·</span><a href="/b" style="color:#000000;background-color:#ffffff">GitHub</a><span aria-hidden="true" style="color:#eeeeee;background-color:#ffffff">|</span><span aria-hidden="true" style="color:#eeeeee;background-color:#ffffff">→</span>"#,
            "WCAG 2.2 1.4.3 exception: text that is pure decoration; an aria-hidden separator glyph (·, |, →) with no letter or digit carries nothing (casoon/barrierlab#221, www.casoon.de footer)")
            .variant("reine Dekoration: aria-hidden Trennzeichen"),
        negative(tu, r#"<span aria-hidden="true" style="color:#eeeeee;background-color:#ffffff">·</span><span aria-hidden="true" style="color:#eeeeee;background-color:#ffffff">|</span>"#,
            "WCAG 2.2 1.4.3 exception: pure decoration is not checked at all — no open question either (casoon/barrierlab#221)")
            .variant("reine Dekoration: auch nicht offen"),
        review(tu, r#"<a href="/a" style="color:#000000;background-color:#ffffff">Accessibility</a><span style="color:#eeeeee;background-color:#ffffff">·</span><a href="/b" style="color:#000000;background-color:#ffffff">GitHub</a>"#,
            "ACT afw4f7 expectation: text that does not express anything in human language is exempt; without aria-hidden the author did not mark the glyph as decoration, so whether it says something is for a human — open, not failed")
            .variant("Trennzeichen ohne aria-hidden: offen"),
        review(tu, r#"<p style="color:#000000;background-color:#666666">----====++++****%%%%</p>"#,
            "ACT afw4f7 (passed example: a row of symbols does not convey anything in human language); 3.66:1 is below 4.5:1, a human decides whether it means something")
            .variant("Zeichenreihe ohne Buchstaben: offen"),
        negative(ti, r#"<p style="color:#000000;background-color:#666666">----====++++****%%%%</p>"#,
            "ACT afw4f7 expectation: text that does not express anything in human language is exempt — no FAIL")
            .variant("Zeichenreihe ohne Buchstaben: kein FAIL"),
        negative(ti, r#"<p style="color:#ffffff;background-color:#ffffff">Hidden text</p>"#,
            "ACT afw4f7 applies to visible text; definition 'visible': text whose transparency would change no pixel (colour equals background) is not visible; WCAG 1.4.3 exempts text not visible to anyone")
            .variant("Textfarbe gleich Hintergrund: nicht sichtbar"),
        negative(ti, r#"<label style="color:#888888;background-color:#ffffff">Name <input type="text" disabled></label><label for="pet" style="color:#888888;background-color:#ffffff">Pet</label><input id="pet" disabled><span id="nick" style="color:#888888;background-color:#ffffff">Nickname</span><div role="textbox" aria-labelledby="nick" aria-disabled="true"></div>"#,
            "WCAG 2.2 1.4.3 exception: text that is part of an inactive user interface component; ACT afw4f7 excludes the 'disabled label' (used in the accessible name of a disabled widget) via label, label for and aria-labelledby")
            .variant("Beschriftung eines inaktiven Bedienelements"),
        fail(ti, r#"<label for="city" style="color:#888888;background-color:#ffffff">City</label><input id="city">"#,
            "WCAG 2.2 1.4.3: the label of an enabled control is measured (3.54:1 < 4.5:1)")
            .variant("Beschriftung eines aktiven Bedienelements bleibt gemessen"),
        // --- genau bekannte Farbpaare (Verlauf, opacity, text-shadow) ---
        fail(ti, r#"<p style="--pairs:#b3b3b3/#ffffff">Faded text</p>"#,
            "CSS Color 4 opacity: black text at opacity .3 over white is drawn as #b3b3b3, 2.10:1 < 4.5:1 (ACT afw4f7 failed example: opacity)")
            .variant("Farbpaare: durchgehend zu schwach"),
        fail(ti, r#"<span style="--pairs:#7b7b7b/#ffffff,#484848/#000000">Hello</span>"#,
            "ACT afw4f7 'highest possible contrast' between two sets of colours: 4.23:1 and 2.30:1, both below 4.5:1")
            .variant("Farbpaare: Verlauf, jede Stelle zu schwach"),
        review(tu, r#"<p style="--pairs:#333333/#ffffff,#333333/#0000ff">Over a gradient</p>"#,
            "ACT afw4f7 (passed example: gradient, the text lies over the light part): 12.64:1 over white, 1.47:1 over blue; a static host does not know where the text lies — open, not failed")
            .variant("Farbpaare: Verlauf, teils ausreichend"),
        negative(ti, r#"<p style="--pairs:#333333/#ffffff,#333333/#0000ff">Over a gradient</p>"#,
            "ACT afw4f7: highest possible contrast reaches 4.5:1 — no FAIL")
            .variant("Farbpaare: Verlauf teils ausreichend, kein FAIL"),
        review(tu, r#"<p style="--pairs:#000000/#737373;--halo:#ffffff">Shadowed text</p>"#,
            "Understanding 1.4.3 (halo around text); ACT afw4f7 passed example: 4.43:1 against the background, but a white text shadow sets the glyphs off with 21:1 — open, not failed")
            .variant("Farbpaare: Schatten rettet"),
        fail(ti, r#"<p style="--pairs:#000000/#666666;--halo:#333333">Shadowed text</p>"#,
            "WCAG 2.2 1.4.3: 3.66:1 against the background, and the shadow (#333333) does not reach 4.5:1 either")
            .variant("Farbpaare: Schatten hilft nicht"),
        negative(ti, r#"<p style="--pairs:#ffffff/#ffffff">Fully transparent</p>"#,
            "ACT afw4f7 'visible': text drawn in the colour of its background (opacity: 0) is not visible")
            .variant("Farbpaare: nicht sichtbar"),
        untested(tu, r#"<p style="--pairs:none">Unreadable shadow</p>"#,
            "WCAG 2.2 1.4.3: the host knows the pairs are needed but cannot read them — not passed (docs/conventions.md)")
            .variant("Farbpaare: nicht bestimmbar"),
        fail(ti, r#"<span aria-hidden="true" style="color:#eeeeee;background-color:#ffffff">Weiter</span>"#,
            "WCAG 2.2 1.4.3: letters under aria-hidden are content that is merely hidden from assistive technology, not pure decoration (auditmysite#47)")
            .variant("aria-hidden mit Buchstaben bleibt gemessen"),
        negative(ti, r#"<p style="display:none;color:#777777;background-color:#888888">Hidden note</p><p hidden style="color:#777777;background-color:#888888">Hidden note</p><p style="visibility:hidden;color:#777777;background-color:#888888">Hidden note</p>"#,
            "ACT afw4f7: applies only to visible text; display:none / hidden / visibility:hidden text is not presented")
            .variant("versteckt per CSS und hidden-Attribut"),
        negative(ti, r#"<a href="/skip" style="--visually-hidden:1;color:#777777;background-color:#888888">Skip to content</a>"#,
            "ACT afw4f7: text that is not visible (clipped sr-only pattern) is not applicable")
            .variant("optisch verborgen (sr-only)"),
        negative(ti, r#"<button disabled style="color:#777777;background-color:#888888">Send</button><div role="button" aria-disabled="true" style="color:#777777;background-color:#888888">Send</div><fieldset disabled><button style="color:#777777;background-color:#888888">Save</button></fieldset>"#,
            "WCAG 2.2 1.4.3 exception: text that is part of an inactive user interface component; ACT afw4f7 excludes text of disabled widgets")
            .variant("Regression: inaktive Bedienelemente (disabled, aria-disabled, fieldset)"),
        fail(ti, r#"<button style="color:#777777;background-color:#888888">Send</button>"#, U143)
            .variant("aktives Bedienelement"),
        fail(ti, r#"<div><template shadowrootmode="open"><p style="color:#777777;background-color:#888888">Shadow text</p></template></div>"#,
            "WCAG 2.2 1.4.3; shadow DOM content is rendered like light DOM")
            .variant("Shadow DOM"),
        fail(ti, r#"<p style="color:#000000;--bg-unknown:1;--backdrop:0.1,0.1,0.1,0.1,0.1,0.1,0.1,0.1,0.1,0.1">Over a dark photo</p>"#,
            "WCAG 2.2 1.4.3 over a sampled backdrop: black text over luminance 0.1 reaches 3:1, below 4.5:1")
            .variant("abgetasteter Hintergrund, durchgehend zu dunkel"),
        na(ti, r#"<img src="logo.png" alt=""><div></div>"#, "ACT afw4f7: applies to text nodes only; no text here"),
        // --- nicht bestimmbar ---
        untested(tu, r#"<p style="--bg-unknown:1">Text over an unknown background</p>"#,
            "WCAG 2.2 1.4.3 needs both colours; without a resolvable background the ratio cannot be determined automatically — not passed (docs/conventions.md)")
            .count(1),
        untested(tu, r#"<p style="background-image:url(hero.jpg)">Text over a photo</p>"#,
            "Understanding 1.4.3: text over background images must be checked against the image; unresolved here")
            .variant("background-image ohne Abtastung"),
        untested(tu, r#"<p style="--obscured:1;color:#777777;background-color:#888888">Covered by a banner</p>"#,
            "WCAG 2.2 1.4.3: a fixed overlay covering the text makes its rendered contrast unmeasurable — not passed")
            .variant("überdeckt"),
        untested(tu, r#"<p style="--animating:1;color:#999999;background-color:#ffffff">Pulsing notice</p>"#,
            "docs/conventions.md: colours measured mid-animation are not the final ones — not judged (auditmysite#706)")
            .variant("noch in Bewegung")
            .count(1),
        review(tu, r#"<p style="color:#000000;--bg-unknown:1;--backdrop:0.1,0.1,0.1,0.1,0.1,1,1,1,1,1">Over a gradient</p>"#,
            "Understanding 1.4.3 (gradients/images): the ratio varies over the box; median meets 4.5:1, darker parts reach 3:1 — a human decides")
            .variant("abgetasteter Hintergrund, teils zu dunkel"),
        negative(tu, r#"<p style="color:#000000;--bg-unknown:1;--backdrop:1,1,1,1,1,1,1,1,1,1">Over a bright photo</p>"#,
            "WCAG 2.2 1.4.3: sampled backdrop gives 21:1 throughout — determinable and sufficient"),
        untested(tu, r#"<div aria-hidden="true"><p style="--pairs:#adadae/#ffffff;--opacity:0.36">Drama</p></div>"#,
            "casoon/barrierlab#363 (apple.com): dimmed aria-hidden carousel slide; the measured state may not be the presented one")
            .variant("abgedunkelt unter aria-hidden")
            .count(1),
        negative(tu, r#"<p style="color:#000000;background-color:#ffffff">Plain text</p>"#,
            "WCAG 2.2 1.4.3: both colours known — determinable"),
        negative(tu, r#"<p hidden style="--bg-unknown:1">Hidden</p>"#,
            "ACT afw4f7: hidden text is not applicable")
            .variant("versteckt"),
        na(tu, r#"<div></div>"#, "ACT afw4f7: no text"),
        // --- 1.4.6 ---
        fail(te, r#"<p style="color:#313131;background-color:#bebebe">Opening hours</p>"#, U146)
            .variant("Grenze: 6,99905:1, normaler Text")
            .count(1),
        negative(te, r#"<p style="--animating:1;color:#777777;background-color:#ffffff">Pulsing notice</p>"#,
            "1.4.6 reports only what passes 1.4.3; a text still animating is open there (auditmysite#706)")
            .variant("noch in Bewegung"),
        negative(te, r#"<p style="color:#2a2a2a;background-color:#b5b5b5">Opening hours</p>"#, U146)
            .variant("Grenze: 7,00005:1, normaler Text"),
        fail(te, r#"<p style="font-size:24px;color:#6d6d6d;background-color:#efefef">Opening hours</p>"#, U146)
            .variant("Grenze: 4,49995:1, großer Text"),
        negative(te, r#"<p style="font-size:24px;color:#282828;background-color:#8e8e8e">Opening hours</p>"#, U146)
            .variant("Grenze: 4,50017:1, großer Text"),
        negative(te, r#"<button disabled style="color:#313131;background-color:#bebebe">Send</button>"#,
            "WCAG 2.2 1.4.6 exception: text of an inactive user interface component")
            .variant("Regression: inaktives Bedienelement"),
        fail(te, r#"<p style="--pairs:#666666/#ffffff">Faded text</p>"#,
            "CSS Color 4 opacity: black text at opacity .6 over white is drawn as #666666, 5.74:1 meets 4.5:1 but not 7:1 (ACT 09o5cg failed example: opacity)")
            .variant("Farbpaare: AA erreicht, AAA nicht"),
        fail(te, r#"<span style="--pairs:#6b6b6b/#ffffff,#6b6b6b/#000000">Hello</span>"#,
            "ACT 09o5cg 'highest possible contrast': 5.33:1 and 3.94:1 — open under AA, but every pair misses 7:1")
            .variant("Farbpaare: AA offen, AAA überall verfehlt"),
        negative(te, r#"<p style="--pairs:#595959/#ffffff,#595959/#000000">Over a gradient</p>"#,
            "ACT 09o5cg 'highest possible contrast': 7.01:1 over white reaches 7:1 — no FAIL; the open AA question is reported under 1.4.3")
            .variant("Farbpaare: AAA teils erreicht"),
        na(te, r#"<div></div>"#, "WCAG 2.2 1.4.6 applies to text; no text"),
    ]
}

fn control() -> Vec<Fall> {
    let ci = "contrast/control-insufficient";
    let cu = "contrast/control-undetermined";
    vec![
        fail(ci, r#"<div style="background-color:#666666"><input type="checkbox" aria-label="Agree" style="appearance:none;border-top-style:solid;border-top-width:1px;border-top-color:#1b1b1b"></div>"#, U1411)
            .variant("Grenze: Rahmen 2,9998:1")
            .count(1),
        negative(ci, r#"<div style="background-color:#6d6d6d"><input type="checkbox" aria-label="Agree" style="appearance:none;border-top-style:solid;border-top-width:1px;border-top-color:#242424"></div>"#, U1411)
            .variant("Grenze: Rahmen 3,000004:1"),
        fail(ci, r#"<div style="background-color:#666666"><span role="switch" aria-checked="false" tabindex="0" aria-label="Dark mode" style="appearance:none;background-color:#1b1b1b"></span></div>"#, U1411)
            .variant("ARIA-Schalter, eigene Fläche statt Rahmen"),
        negative(ci, r#"<div style="background-color:#666666"><input type="checkbox" aria-label="Agree" style="border-top-style:solid;border-top-width:1px;border-top-color:#1b1b1b"></div>"#,
            "Understanding 1.4.11: controls drawn by the user agent (appearance not none) are not modified by the author and are exempt")
            .variant("natives Element"),
        negative(ci, r#"<div style="background-color:#666666"><input type="checkbox" disabled aria-label="Agree" style="appearance:none;border-top-style:solid;border-top-width:1px;border-top-color:#1b1b1b"></div>"#,
            "WCAG 2.2 1.4.11 exception: inactive user interface components")
            .variant("Regression: inaktives Bedienelement"),
        negative(ci, r#"<div style="background-color:#666666"><input type="checkbox" hidden aria-label="Agree" style="appearance:none;border-top-style:solid;border-top-width:1px;border-top-color:#1b1b1b"></div>"#,
            "WCAG 2.2 1.4.11: a control that is not rendered has no visual boundary")
            .variant("versteckt"),
        na(ci, r#"<div style="background-color:#666666"><p>No controls</p></div>"#, "WCAG 2.2 1.4.11 (UI components): no checkbox, radio, switch or slider"),
        untested(cu, r#"<div style="--bg-unknown:1"><input type="radio" name="r" aria-label="One" style="appearance:none;border-top-style:solid;border-top-width:1px;border-top-color:#1b1b1b"></div>"#,
            "WCAG 2.2 1.4.11 needs the adjacent colour; an unresolved background is not a pass (docs/conventions.md)")
            .count(1),
        negative(cu, r#"<div style="background-color:#ffffff"><input type="radio" name="r" aria-label="One" style="appearance:none;border-top-style:solid;border-top-width:1px;border-top-color:#1b1b1b"></div>"#,
            "WCAG 2.2 1.4.11: adjacent colour known — determinable"),
        negative(cu, r#"<div style="--bg-unknown:1"><input type="radio" name="r" aria-label="One"></div>"#,
            "Understanding 1.4.11: native (user-agent drawn) control, nothing for the author to measure")
            .variant("natives Element"),
        na(cu, r#"<div style="--bg-unknown:1"><p>No controls</p></div>"#, "WCAG 2.2 1.4.11: no custom control"),
    ]
}

fn order() -> Vec<Fall> {
    let id = "order/visual-mismatch";
    let q = "WCAG 2.2 SC 1.3.2 / 2.4.3; C27: DOM order should match visual order; reordering via flex-direction *-reverse or order over content is a hint, REVIEW per docs/packages/a11y-rules.md (heuristics)";
    vec![
        review(id, r#"<div style="display:flex;flex-direction:row-reverse"><a href="/a">First</a><a href="/b">Second</a></div>"#, q)
            .count(1),
        review(id, r#"<div style="display:flex"><a href="/a" style="order:2">First</a><a href="/b">Second</a></div>"#, q)
            .variant("order"),
        review(id, r#"<div style="display:flex;flex-direction:column-reverse"><p>Step one</p><p>Step two</p></div>"#, q)
            .variant("nur Text: 1.3.2 Lesereihenfolge"),
        negative(id, r#"<div style="display:flex;flex-direction:row"><a href="/a">First</a><a href="/b">Second</a></div>"#,
            "C27: DOM order matches visual order"),
        negative(id, r#"<div style="display:flex"><a href="/a" style="order:0">First</a><a href="/b">Second</a></div>"#,
            "C27: order 0 keeps source order")
            .variant("order: 0"),
        negative(id, r#"<div style="display:flex;flex-direction:row-reverse"><a href="/story"><img src="t.jpg" alt=""></a><a href="/story">Headline</a></div>"#,
            "WCAG 2.2 2.4.3: a focus order that leads to the same destination preserves meaning and operability")
            .variant("Teaserkarte, ein Ziel"),
        negative(id, r#"<div style="display:flex;flex-direction:row-reverse"><a href="/a">Only</a></div>"#,
            "WCAG 2.2 1.3.2: one item has no sequence to change")
            .variant("ein Kind"),
        na(id, r#"<p>Plain paragraph</p>"#, "1.3.2 / 2.4.3: no CSS reordering"),
        not_run(id, r#"<!DOCTYPE html><html lang="en" style="--unmeasured: flex-reversed order"><head><title>T</title></head><body><p>Text</p></body></html>"#,
            "docs/conventions.md: not measured is not passed"),
    ]
}

fn motion() -> Vec<Fall> {
    let id = "motion/infinite-animation";
    let q = "WCAG 2.2 SC 2.2.2: moving content that starts automatically and lasts more than five seconds needs a pause/stop/hide mechanism; REVIEW per docs (heuristic)";
    vec![
        review(id, r#"<div style="animation-iteration-count:infinite">Spinning badge</div>"#, q).count(1),
        fail(
            id,
            r#"<marquee>Breaking news</marquee>"#,
            "WCAG 2.2 SC 2.2.2, F16: <marquee> scrolls endlessly without a user pause mechanism",
        )
        .variant("marquee"),
        review(id, r#"<div><span style="--infinite-animation:1">a</span><span style="--infinite-animation:1">b</span></div>"#, q)
            .variant("Gruppe: eine Bewegung")
            .count(1),
        review(id, r#"<div aria-hidden="true" style="--infinite-animation:1">Decorative loop</div>"#,
            "WCAG 2.2 2.2.2 concerns visible movement; aria-hidden does not stop it")
            .variant("aria-hidden, aber sichtbar"),
        negative(id, r#"<div style="animation-iteration-count:infinite">Spinning badge</div><button>Pause animation</button>"#,
            "WCAG 2.2 2.2.2: a mechanism to pause is provided (G4)"),
        negative(id, r#"<div style="--infinite-animation:1">Loop</div><input type="checkbox" id="m"><label for="m">Reduce motion</label>"#,
            "WCAG 2.2 2.2.2 (G4): a control to stop motion")
            .variant("Schalter über label for"),
        negative(id, r#"<div style="animation-iteration-count:3">Short pulse</div>"#,
            "WCAG 2.2 2.2.2 applies to movement lasting more than five seconds; a finite animation ends")
            .variant("endliche Animation"),
        negative(id, r#"<div style="display:none;--infinite-animation:1">Loop</div>"#,
            "WCAG 2.2 2.2.2: content not displayed does not move")
            .variant("versteckt"),
        na(id, r#"<p>Static text</p>"#, "WCAG 2.2 2.2.2: no moving content"),
        not_run(id, r#"<!DOCTYPE html><html lang="en" style="--unmeasured: animation"><head><title>T</title></head><body><p>Text</p></body></html>"#,
            "docs/conventions.md: not measured is not passed"),
    ]
}

fn long_motion() -> Vec<Fall> {
    let id = "motion/long-animation";
    let q = "WCAG 2.2 SC 2.2.2: moving or blinking content that starts automatically and lasts more than five seconds needs a pause/stop/hide mechanism; REVIEW (heuristic)";
    vec![
        review(id, r#"<p style="--animation-seconds:6">Pulsing notice</p>"#, q).count(1),
        review(id, r#"<div><span style="--animation-seconds:60">a</span><span style="--animation-seconds:60">b</span></div>"#, q)
            .variant("Gruppe: eine Bewegung")
            .count(1),
        review(id, r#"<div style="--infinite-animation:1;--animation-seconds:60"><p style="--animation-seconds:60">Pulsing inside a loop</p></div>"#,
            "WCAG 2.2 2.2.2: the inner element has a movement of its own")
            .variant("endliche Animation in einer endlosen")
            .count(1),
        negative(id, r#"<p style="--animation-seconds:5">Short pulse</p>"#,
            "WCAG 2.2 2.2.2: not more than five seconds")
            .variant("Grenze: genau fünf Sekunden"),
        negative(id, r#"<p style="--animation-seconds:60">Pulsing notice</p><button>Pause animation</button>"#,
            "WCAG 2.2 2.2.2: a mechanism to pause is provided (G4)")
            .variant("Schalter"),
        negative(id, r#"<p style="display:none;--animation-seconds:60">Pulsing notice</p>"#,
            "WCAG 2.2 2.2.2: content not displayed does not move")
            .variant("versteckt"),
        negative(id, r#"<p style="--infinite-animation:1;--animation-seconds:60">Loop</p>"#,
            "one element is reported under one of the two ids: motion/infinite-animation")
            .variant("zugleich endlos"),
        na(id, r#"<p>Static text</p>"#, "WCAG 2.2 2.2.2: no moving content"),
        not_run(id, r#"<!DOCTYPE html><html lang="en" style="--unmeasured: animation"><head><title>T</title></head><body><p>Text</p></body></html>"#,
            "docs/conventions.md: not measured is not passed"),
    ]
}

fn reflow() -> Vec<Fall> {
    let id = "reflow/min-width";
    let q = "WCAG 2.2 SC 1.4.10: content reflows at 320 CSS px without horizontal scrolling; a min-width above 320 px forces it; REVIEW per docs (heuristic)";
    vec![
        review(id, r#"<div style="min-width:321px">Wide box</div>"#, q).variant("Grenze: 321 px").count(1),
        negative(id, r#"<div style="min-width:320px">Box</div>"#, q).variant("Grenze: 320 px passt"),
        review(id, r#"<div style="min-width:400px"><div style="min-width:400px">Inner</div></div>"#, q)
            .variant("verschachtelt: nur das äußerste")
            .count(1),
        negative(id, r#"<table style="min-width:600px"><tr><td>a</td></tr></table><pre style="min-width:600px"><span style="min-width:600px">code</span></pre>"#,
            "Understanding 1.4.10: content requiring two-dimensional layout (data tables, code, images, video) is exempt")
            .variant("Ausnahme 2D-Inhalt"),
        negative(id, r#"<div hidden style="min-width:600px">Hidden</div>"#, "1.4.10: content not rendered does not scroll")
            .variant("versteckt"),
        na(id, r#"<p>Text</p>"#, "1.4.10: no min-width"),
        not_run(id, r#"<!DOCTYPE html><html lang="en" style="--unmeasured: min-width"><head><title>T</title></head><body><p>Text</p></body></html>"#,
            "docs/conventions.md: not measured is not passed"),
    ]
}

fn only_pointer() -> Vec<Fall> {
    let id = "keyboard/pointer-only";
    let q = "WCAG 2.2 SC 2.1.1 / 4.1.2: something that looks clickable without role or focusability cannot be operated by keyboard (F54, F59); REVIEW per docs (heuristic)";
    vec![
        review(id, r#"<div style="cursor:pointer">Search</div>"#, q).count(1),
        fail(
            id,
            r#"<img src="go.png" alt="Go" onclick="go()">"#,
            "WCAG 2.2 SC 2.1.1, F54: inline onclick without keyboard handler, tabindex, or interactive role",
        )
        .variant("onclick ohne Tastatur")
        .count(1),
        review(
            id,
            r#"<div style="cursor:pointer"><span>Search</span> <span>now</span></div>"#,
            q,
        )
        .variant("vererbtes cursor: nur der Ursprung")
        .count(1),
        negative(
            id,
            r#"<div style="cursor:pointer"><a href="/s">Search</a></div>"#,
            "WCAG 2.2 2.1.1: the card's click lands on a keyboard-operable link inside",
        )
        .variant("Kartenmuster"),
        negative(
            id,
            r#"<button style="cursor:pointer">Search</button>"#,
            "WCAG 2.2 2.1.1: native button is keyboard operable",
        )
        .variant("nativ"),
        negative(
            id,
            r#"<div role="button" tabindex="0" style="cursor:pointer">Search</div>"#,
            "WAI-ARIA 1.2 button role with tabindex: focusable widget",
        )
        .variant("ARIA-Rolle"),
        negative(
            id,
            r#"<div style="cursor:pointer"></div>"#,
            "WCAG 2.2 2.1.1: an empty box offers no function to reach",
        )
        .variant("ohne Inhalt"),
        negative(
            id,
            r#"<div hidden style="cursor:pointer">Search</div>"#,
            "2.1.1: not rendered",
        )
        .variant("versteckt"),
        na(id, r#"<p>Text</p>"#, "2.1.1: nothing looks clickable"),
        not_run(
            id,
            r#"<!DOCTYPE html><html lang="en" style="--unmeasured: cursor"><head><title>T</title></head><body><p>Text</p></body></html>"#,
            "docs/conventions.md: not measured is not passed",
        ),
    ]
}

fn covered() -> Vec<Fall> {
    let id = "focus/obscured";
    let q = "WCAG 2.2 SC 2.4.11: a focused component is not entirely hidden by author-created content (sticky/fixed); REVIEW per docs (heuristic)";
    vec![
        review(id, r#"<button style="--obscured:1">Buy</button>"#, q).count(1),
        review(
            id,
            r#"<header style="--hides-focus:1">Sticky bar</header>"#,
            q,
        )
        .variant("Leiste ohne scroll-padding"),
        negative(
            id,
            r#"<p style="--obscured:1">Covered text</p>"#,
            "WCAG 2.2 2.4.11 applies to components that receive focus",
        )
        .variant("nicht fokussierbar"),
        negative(
            id,
            r#"<div tabindex="-1" style="--obscured:1">Panel</div>"#,
            "2.4.11: not in the sequential focus order",
        )
        .variant("tabindex=-1"),
        negative(
            id,
            r#"<button>Buy</button>"#,
            "2.4.11: nothing covers the control",
        ),
        na(
            id,
            r#"<p>Text</p>"#,
            "2.4.11: no focusable content, nothing fixed",
        ),
        not_run(
            id,
            r#"<!DOCTYPE html><html lang="en" style="--unmeasured: obscured hides-focus"><head><title>T</title></head><body><button>Buy</button></body></html>"#,
            "docs/conventions.md: not measured is not passed",
        ),
    ]
}

fn targets() -> Vec<Fall> {
    let id = "targets/size";
    vec![
        review(id, r#"<button style="--w:16px;--h:16px">A</button><button style="--x:20px;--w:16px;--h:16px">B</button>"#, U258)
            .count(2),
        review(id, r#"<button style="--w:16px;--h:16px">A</button><button style="--x:23px;--w:16px;--h:16px">B</button>"#, U258)
            .variant("Grenze Abstand: Mitten 23 px, Kreise schneiden sich")
            .count(2),
        negative(id, r#"<button style="--w:16px;--h:16px">A</button><button style="--x:24px;--w:16px;--h:16px">B</button>"#, U258)
            .variant("Grenze Abstand: Mitten 24 px, Kreise berühren sich nur"),
        review(id, r#"<button style="--w:23.5px;--h:24px">A</button><button style="--x:23.5px;--w:23.5px;--h:24px">B</button>"#, U258)
            .variant("Grenze Größe: 23,5 × 24 px"),
        negative(id, r#"<button style="--w:24px;--h:24px">A</button><button style="--x:24px;--w:24px;--h:24px">B</button>"#, U258)
            .variant("Grenze Größe: 24 × 24 px"),
        negative(id, r#"<button style="--w:16px;--h:16px">A</button><button style="--x:100px;--w:16px;--h:16px">B</button>"#, U258)
            .variant("Abstandsausnahme"),
        review(id, r#"<div role="button" tabindex="0" style="--w:16px;--h:16px">A</div><button style="--x:16px;--w:16px;--h:16px">B</button>"#, U258)
            .variant("ARIA-Rolle"),
        negative(id, r#"<p>Read the <a href="/a" style="--w:18px;--h:16px">terms</a> and the <a href="/b" style="--x:20px;--w:18px;--h:16px">privacy notice</a> now.</p>"#,
            "WCAG 2.2 2.5.8 exception 'Inline': target in a sentence")
            .variant("Ausnahme inline"),
        negative(id, r#"<a href="/cart" style="--w:16px;--h:16px">C</a><button style="--x:16px;--w:100px;--h:30px">Search</button><a href="/cart" style="--y:100px">Cart</a>"#,
            "WCAG 2.2 2.5.8 exception 'Equivalent': the function is available through a different control that meets the criterion")
            .variant("Ausnahme gleichwertig"),
        review(id, r#"<a href="/cart" style="--w:16px;--h:16px">C</a><button style="--x:16px;--w:100px;--h:30px">Search</button><a href="/cart" aria-hidden="true" tabindex="-1" style="--y:100px">Cart</a>"#,
            "WCAG 2.2 2.5.8 'Equivalent' requires a usable equivalent; one under aria-hidden is not (auditmysite#706)")
            .variant("Gegenstück unter aria-hidden zählt nicht")
            .count(1),
        negative(id, r#"<label><input type="checkbox" style="--w:13px;--h:13px"> Remember me</label><button style="--x:13px;--w:100px;--h:30px">Go</button>"#,
            "Understanding 2.5.8: the label of a checkbox is part of its target")
            .variant("Ziel durch Label"),
        negative(id, r#"<button style="--w:16px;--h:16px">A</button><button style="--x:16px;--w:16px;--h:16px;pointer-events:none">B</button><button inert style="--x:-16px;--w:16px;--h:16px">C</button>"#,
            "Understanding 2.5.8: a target is a region that responds to pointer input; pointer-events:none and inert elements are not targets (auditmysite#705)")
            .variant("Nachbarn ohne Zeigerereignisse"),
        negative(id, r#"<button style="--w:16px;--h:16px">A</button><button hidden style="--x:16px;--w:16px;--h:16px">B</button>"#,
            "2.5.8: a hidden element is not a target")
            .variant("versteckter Nachbar"),
        untested(id, r#"<button style="--w:16px;--h:16px;--animating:1">A</button><button style="--x:16px;--w:16px;--h:16px;--animating:1">B</button>"#,
            "docs/conventions.md: a size measured mid-animation is not the final size — not judged (auditmysite#706)")
            .variant("noch in Bewegung")
            .count(2),
        na(id, r#"<p>No controls</p>"#, "2.5.8 applies to pointer targets only"),
    ]
}

fn targets_enhanced() -> Vec<Fall> {
    let id = "targets/size-enhanced";
    vec![
        review(id, r#"<button style="--w:44px;--h:43.5px">Save</button>"#, U255)
            .variant("Grenze: 44 × 43,5 px")
            .count(1),
        negative(id, r#"<button style="--w:44px;--h:44px">Save</button>"#, U255).variant("Grenze: 44 × 44 px"),
        review(id, r#"<button style="--w:16px;--h:16px">X</button>"#, "WCAG 2.2 SC 2.5.5 has no spacing exception")
            .variant("allein, aber zu klein")
            .count(1),
        negative(id, r#"<p>Read the <a href="/a" style="--w:30px;--h:16px">terms</a> now.</p>"#,
            "WCAG 2.2 2.5.5 exception 'Inline'")
            .variant("Ausnahme inline"),
        negative(id, r#"<a href="/a" style="--w:30px;--h:30px">H</a><a href="/a" style="--y:100px;--w:44px;--h:44px">Home</a>"#,
            "WCAG 2.2 2.5.5 exception 'Equivalent'")
            .variant("Ausnahme gleichwertig"),
        untested(id, r#"<button style="--w:30px;--h:30px;--animating:1">Save</button>"#,
            "docs/conventions.md: size measured mid-animation is not judged")
            .variant("noch in Bewegung")
            .count(1),
        na(id, r#"<p>No controls</p>"#, "2.5.5 applies to pointer targets only"),
    ]
}

fn focus() -> Vec<Fall> {
    let im = "focus/indicator-missing";
    let q = "WCAG 2.2 SC 2.4.7: keyboard focus indicator visible (F78, F55); REVIEW per docs (heuristic)";
    vec![
        review(im, r#"<button style="--focus-visible:0">Save</button><button>Cancel</button>"#, q).count(1),
        review(im, r#"<div role="button" tabindex="0" style="--focus-visible:0">Save</div>"#, q).variant("ARIA-Rolle mit tabindex"),
        fail(im, r#"<a href="/statements" style="--focus-visible:removed">Statement</a><button>Cancel</button>"#,
            "WCAG F78; auditmysite corpus interaction_outline_removed: the author removed the outline and nothing replaces it on focus")
            .count(1),
        review(im, r#"<a href="/x" style="--focus-visible:removed" onfocus="mark(this)">x</a>"#,
            "ACT oj04fd: a focus handler may set the indicator by script, which no stylesheet shows: open, not failed")
            .variant("Fokus-Handler"),
        negative(im, r#"<button>Save</button><a href="/x">Link</a>"#, "2.4.7: focus change is visible"),
        negative(im, r#"<div tabindex="-1" style="--focus-visible:0">Panel</div><button disabled style="--focus-visible:0">Off</button>"#,
            "2.4.7 applies to keyboard-operable components in the focus order")
            .variant("nicht per Tab erreichbar"),
        negative(im, r#"<button hidden style="--focus-visible:0">Save</button>"#, "2.4.7: not rendered").variant("versteckt"),
        na(im, r#"<p>Text only</p>"#, "2.4.7: no focusable component"),
        not_run(im, r#"<!DOCTYPE html><html lang="en" style="--unmeasured: focus-visible"><head><title>T</title></head><body><button>Save</button><a href="/x">Link</a></body></html>"#,
            "docs/conventions.md: focus visibility not measured is not passed"),
        not_run(im, r#"<!DOCTYPE html><html lang="en" style="--unmeasured: layout"><head><title>T</title></head><body><button>Save</button></body></html>"#,
            "docs/conventions.md: host without layout data")
            .variant("kein Layout"),
    ]
}

fn lists() -> Vec<Fall> {
    let id = "lists/role-redundant";
    let q = "ARIA in HTML: role=list on ul/ol is redundant (best practice, no SC; docs/packages/a11y-rules.md, auditmysite#779)";
    vec![
        review(id, r#"<ul role="list"><li>One</li><li>Two</li></ul>"#, q).count(1),
        review(id, r#"<ol role="list"><li>One</li></ol>"#, q).variant("ol"),
        negative(id, r#"<ul role="list" style="list-style-type:none"><li>One</li></ul>"#,
            "auditmysite#644: WebKit drops list semantics with list-style-type:none; the explicit role restores them, so it is not redundant")
            .variant("list-style-type: none"),
        negative(id, r#"<ul><li>One</li></ul>"#, "ARIA in HTML: implicit role, nothing redundant"),
        na(id, r#"<div role="list"><div role="listitem">One</div></div>"#, "ARIA in HTML: only ul/ol have an implicit list role"),
        not_run(id, r#"<!DOCTYPE html><html lang="en" style="--unmeasured: style"><head><title>T</title></head><body><ul role="list"><li>One</li></ul></body></html>"#,
            "docs/conventions.md: list-style-type not measured is not passed"),
    ]
}

fn links() -> Vec<Fall> {
    let id = "color/link-indistinct";
    let q = "WCAG 2.2 SC 1.4.1; F73: links in running text not visually evident without colour";
    vec![
        fail(id, r#"<p>Please read the <a href="/terms" style="text-decoration:none;color:#0000ee">terms of service</a> before you continue with the order.</p>"#, q)
            .count(1),
        negative(id, r#"<p>Please read the <a href="/terms">terms of service</a> before you continue with the order.</p>"#,
            "WCAG 2.2 1.4.1, C15/G183: underline distinguishes the link"),
        negative(id, r#"<p>Please read the <a href="/terms" style="text-decoration:none;font-weight:bold">terms of service</a> before you continue with the order.</p>"#,
            "WCAG 2.2 1.4.1: a different weight distinguishes the link")
            .variant("fett"),
        negative(id, r#"<p>Please read the <a href="/terms" style="text-decoration:none;background-color:#ffff00">terms of service</a> before you continue with the order.</p>"#,
            "WCAG 2.2 1.4.1: a background distinguishes the link")
            .variant("Hintergrund"),
        negative(id, r#"<nav><p>Go to <a href="/a" style="text-decoration:none">news and articles</a> or elsewhere today.</p></nav>"#,
            "Understanding 1.4.1: link purpose evident from location (navigation), not inline in a text block")
            .variant("Navigation"),
        negative(id, r#"<p><a href="/terms" style="text-decoration:none">Terms of service</a></p>"#,
            "F73 applies to links in text blocks; a link alone is not surrounded by text")
            .variant("kein Fließtext"),
        negative(id, r#"<p style="display:none">Please read the <a href="/terms" style="text-decoration:none">terms of service</a> before you continue.</p>"#,
            "1.4.1: not rendered")
            .variant("versteckt"),
        na(id, r#"<p>A paragraph without links.</p>"#, "1.4.1 / F73: no link"),
        not_run(id, r#"<!DOCTYPE html><html lang="en" style="--unmeasured: style"><head><title>T</title></head><body><p>Please read the <a href="/terms">terms of service</a> before you continue.</p></body></html>"#,
            "docs/conventions.md: text decoration not measured is not passed"),
    ]
}

fn scroll_area() -> Vec<Fall> {
    let id = "keyboard/scrollable-region-not-focusable";
    let q = "WCAG 2.2 SC 2.1.1; ACT 0ssw9k: scrollable content must be reachable with sequential focus navigation";
    let p = "axe scrollable-region-focusable: overflow up to 13 px is layout noise (subpixel, padding), not scrollable content";
    vec![
        fail(
            id,
            r#"<div style="--scroll-overflow:100px">Long terms and conditions text</div>"#,
            q,
        )
        .count(1),
        fail(
            id,
            r#"<div style="--scroll-overflow:13.5px">Long text</div>"#,
            p,
        )
        .variant("Grenze: 13,5 px"),
        negative(
            id,
            r#"<div style="--scroll-overflow:13px">Long text</div>"#,
            p,
        )
        .variant("Grenze: 13 px"),
        negative(
            id,
            r#"<div tabindex="0" style="--scroll-overflow:100px">Long text</div>"#,
            "ACT 0ssw9k: the region itself is in the focus order",
        )
        .variant("tabindex=0"),
        negative(
            id,
            r#"<div style="--scroll-overflow:100px">Long text <a href="/more">more</a></div>"#,
            "ACT 0ssw9k: a focusable descendant makes the content reachable",
        )
        .variant("fokussierbarer Nachfahre"),
        negative(
            id,
            r#"<div style="--scroll-overflow:100px"><img src="a.png" alt=""></div>"#,
            "ACT 0ssw9k: no visible text content to reach",
        )
        .variant("ohne Text"),
        fail(
            id,
            r#"<div style="--scroll-overflow:160px"><img src="a.png" alt="W3C"><img src="b.png" alt="EU"></div>"#,
            "ACT 0ssw9k Failed Example 2: images with alternative text are content to reach",
        )
        .variant("Bilder mit alt"),
        negative(
            id,
            r#"<div inert style="--scroll-overflow:100px">Long text</div>"#,
            "HTML inert: the region is not operable at all",
        )
        .variant("inert"),
        na(
            id,
            r#"<p>Short text</p>"#,
            "ACT 0ssw9k: no scroll container",
        ),
        not_run(
            id,
            r#"<!DOCTYPE html><html lang="en" style="--unmeasured: scroll"><head><title>T</title></head><body><p>Text</p></body></html>"#,
            "docs/conventions.md: scroll extents not measured is not passed",
        ),
    ]
}

fn css_image() -> Vec<Fall> {
    let id = "images/css-image-text-alternative";
    let q = "WCAG 2.2 SC 1.1.1, technique F3: an image inserted with CSS has no text alternative; auditmysite#1181 recorded the gap";
    vec![
        review(
            id,
            r#"<span style="--css-images: before logo.svg"></span>"#,
            q,
        )
        .count(1)
        .variant("::before"),
        review(
            id,
            r#"<span style="--css-images: after status.png"></span>"#,
            q,
        )
        .count(1)
        .variant("::after"),
        review(
            id,
            r#"<div style="--css-images: background chart.png"></div>"#,
            "F3: a content image set with background-image on an empty element",
        )
        .count(1)
        .variant("background-image"),
        review(
            id,
            r#"<div style="--css-images: before a.svg, background b.png"></div>"#,
            q,
        )
        .count(2)
        .variant("zwei Bilder, zwei Befunde"),
        negative(
            id,
            r#"<a href="/" style="--css-images: before home.svg">Home</a>"#,
            "F3: the element's text accompanies the image, as with an icon before a label",
        )
        .variant("Text am Element"),
        negative(
            id,
            r#"<a href="/" aria-label="Home" style="--css-images: before home.svg"></a>"#,
            "WCAG 1.1.1: the element has a name of its own",
        )
        .variant("aria-label"),
        negative(
            id,
            r#"<span aria-hidden="true" style="--css-images: before star.svg"></span>"#,
            "WCAG 1.1.1: decoration is hidden from assistive technology",
        )
        .variant("aria-hidden"),
        negative(
            id,
            r#"<div role="presentation" style="--css-images: background wave.svg"></div>"#,
            "WCAG 1.1.1: an element marked as presentation is decoration",
        )
        .variant("role=presentation"),
        na(
            id,
            r#"<p>Text only</p>"#,
            "WCAG 1.1.1: the stylesheet inserts no image",
        ),
        not_run(
            id,
            r#"<!DOCTYPE html><html lang="en" style="--unmeasured: css-images"><head><title>T</title></head><body><p>Text</p></body></html>"#,
            "docs/conventions.md: stylesheets not known is not passed",
        ),
    ]
}

fn visual_headings() -> Vec<Fall> {
    const ID: &str = "headings/visual-only";
    vec![
        review(
            ID,
            r#"<div style="font-size: 24px; font-weight: bold">Fake Heading</div><p>This paragraph is preceded by a div that is styled to look like a heading</p>"#,
            "WCAG 1.3.1, F2 (Example 1); GDS accessibility-tool-audit „Text formatting used instead of an actual heading“",
        )
        .count(1),
        review(
            ID,
            r#"<p style="font-size: 22.4px">Unsere Leistungen</p><p>Wir planen und bauen Häuser aus Holz.</p>"#,
            "F2; Grenze: 1,4-fache Größe ohne Fettung",
        )
        .variant("Grenze: 1,4"),
        review(
            ID,
            r#"<p style="font-size: 18.4px"><b>Unsere Leistungen</b></p><p>Wir planen und bauen Häuser aus Holz.</p>"#,
            "F2; Grenze: fett und 1,15-fache Größe",
        )
        .variant("Grenze: fett und 1,15"),
        negative(
            ID,
            r#"<p style="font-size: 22px">Unsere Leistungen</p><p>Wir planen und bauen Häuser aus Holz.</p>"#,
            "Grenze: unter 1,4 ohne Fettung",
        )
        .variant("Grenze: 1,375"),
        negative(
            ID,
            r#"<p><b>Unsere Leistungen</b></p><p>Wir planen und bauen Häuser aus Holz.</p>"#,
            "Fett bei gleicher Größe ist auch Hervorhebung",
        )
        .variant("nur fett"),
        negative(
            ID,
            r#"<p style="font-size: 24px">Wir planen seit 1950.</p><p>Und wir bauen Häuser aus Holz, in ganz Europa.</p>"#,
            "Ein ganzer Satz ist ein Vorspann, kein Titel",
        )
        .variant("Vorspann"),
        negative(
            ID,
            r#"<h2>Leistungen</h2><p style="font-size: 24px">Planung und Bau</p><p>Wir planen und bauen Häuser aus Holz.</p>"#,
            "HTML „Subheadings, subtitles, alternative titles and taglines“: der Untertitel ist keine Überschrift",
        )
        .variant("Untertitel"),
        negative(
            ID,
            r#"<p style="font-size: 24px"><a href="/l">Unsere Leistungen</a></p><p>Wir planen und bauen Häuser aus Holz.</p>"#,
            "Ein Link ist als Link bestimmbar; ob er überschreibt, bleibt offen",
        )
        .variant("Link"),
        negative(
            ID,
            r#"<p style="font-size: 24px">1.200</p><p>Kunden in ganz Europa</p>"#,
            "Eine Kennzahl ohne Buchstaben",
        )
        .variant("Kennzahl"),
        negative(
            ID,
            r#"<div style="font-size: 36px">≤ <span>48</span>h</div><p>Antwort auf jede Anfrage</p>"#,
            "Kennzahl mit Einheit: überwiegend keine Buchstaben; casoon.de",
        )
        .variant("Kennzahl mit Einheit"),
        negative(
            ID,
            r#"<h2 style="font-size: 24px">Leistungen</h2><p>Wir planen und bauen Häuser aus Holz.</p>"#,
            "WCAG 1.3.1, H42: ausgezeichnet",
        ),
        na(
            ID,
            r#"<p>Nur ein Absatz</p>"#,
            "Kein Text vor einem Absatz",
        ),
        not_run(
            ID,
            r#"<html lang="de" style="--unmeasured: style"><head><title>T</title></head><body><p>Unsere Leistungen</p><p>Wir planen und bauen Häuser aus Holz.</p></body></html>"#,
            "Ohne Schriftgröße nicht zu entscheiden",
        )
        .variant("ohne Stile"),
    ]
}
