//! Die heuristischen Tier-3-Regeln (liveaudit#6): Jede meldet `REVIEW`, nie
//! `FAIL`, und ohne Layout-Daten des Hosts nichts — außer dem ungemessenen
//! Fokus, der als `NotRun::CapabilityMissing` im Bericht steht.
//!
//! Der Test-Host liest Layout und Geometrie aus `data-*`-Attributen.

use a11y_dom::{
    Arena, ArenaBuilder, ArenaNode, ComputedStyle, Document, Layout, Node, Rect, Rendering,
    Semantics,
};
use a11y_report::{Outcome, Report};
use a11y_rules::run_full;
use accname::IdIndex;

struct Host<'a> {
    doc: &'a Arena,
    ids: IdIndex<'a, ArenaNode<'a>>,
    /// Ob der Host überhaupt Layout liefert.
    layout: bool,
}

impl<'a> Host<'a> {
    fn new(doc: &'a Arena) -> Self {
        Host {
            ids: IdIndex::build(doc.root()),
            doc,
            layout: true,
        }
    }
}

impl Document for Host<'_> {
    type N<'n>
        = ArenaNode<'n>
    where
        Self: 'n;

    fn root(&self) -> Self::N<'_> {
        self.doc.root()
    }
}

impl Semantics for Host<'_> {
    fn role<'n>(&'n self, node: Self::N<'n>) -> Option<String> {
        accname::role(node).map(str::to_string)
    }

    fn accessible_name<'n>(&'n self, node: Self::N<'n>) -> Option<String> {
        accname::name(node, &self.ids)
    }
}

impl Rendering for Host<'_> {
    /// Wie Chrome: `<area>` und `<audio>` ohne `controls` haben aus dem
    /// UA-Stylesheet `display: none`.
    fn computed_style<'n>(&'n self, node: Self::N<'n>) -> Option<ComputedStyle> {
        let ua_none =
            node.is_element("area") || (node.is_element("audio") && !node.has_attr("controls"));
        Some(ComputedStyle {
            color: None,
            background_color: None,
            font_size_px: None,
            font_weight: None,
            display: Some(if ua_none { "none" } else { "block" }.into()),
            visibility: Some("visible".into()),
            ..Default::default()
        })
    }

    /// `data-seconds`: längste endliche Animation. Ohne `layout` nicht gemessen.
    fn finite_animation_s<'n>(&'n self, node: Self::N<'n>) -> Option<f64> {
        self.layout.then(|| {
            node.attr("data-seconds")
                .map_or(0.0, |s| s.parse().unwrap())
        })
    }

    /// `data-size="BxH"` oder `"BxH@X,Y"`; ohne Position bei (0, 0).
    fn bounds<'n>(&'n self, node: Self::N<'n>) -> Option<Rect> {
        let value = node.attr("data-size")?;
        let (size, place) = value.split_once('@').unwrap_or((value, "0,0"));
        let (w, h) = size.split_once('x')?;
        let (x, y) = place.split_once(',')?;
        Some(Rect {
            x: x.parse().ok()?,
            y: y.parse().ok()?,
            width: w.parse().ok()?,
            height: h.parse().ok()?,
        })
    }

    fn layout<'n>(&'n self, node: Self::N<'n>) -> Option<Layout> {
        if !self.layout {
            return None;
        }
        Some(Layout {
            flex_reversed: Some(node.has_attr("data-reversed")),
            order: Some(node.attr("data-order").map_or(0, |o| o.parse().unwrap())),
            min_width_px: Some(
                node.attr("data-min-width")
                    .map_or(0.0, |o| o.parse().unwrap()),
            ),
            cursor_pointer: Some(node.has_attr("data-pointer")),
            infinite_animation: Some(node.has_attr("data-endlos")),
            obscured: Some(node.has_attr("data-verdeckt")),
            hides_focus: Some(node.has_attr("data-leiste")),
            focus_visible: node.attr("data-fokus").map(|f| f == "sichtbar"),
            focus_outline_removed: node.attr("data-fokus").map(|f| f == "entfernt"),
            pointer_events_none: Some(node.has_attr("data-no-pointer")),
            animating: Some(node.has_attr("data-waechst")),
        })
    }
}

fn page() -> ArenaBuilder {
    Arena::builder()
        .open("html")
        .attr("lang", "de")
        .open("head")
        .open("title")
        .text("Seite")
        .close()
        .close()
        .open("body")
}

fn findings<'r>(r: &'r Report, id: &str) -> Vec<&'r a11y_report::Finding> {
    r.findings.iter().filter(|f| f.rule_id == id).collect()
}

/// Der Grund, mit dem `id` als nicht gelaufen vermerkt ist.
fn not_run_reason(r: &Report, id: &str) -> Option<String> {
    r.rule_runs
        .iter()
        .find(|x| x.rule_id == id && x.not_run == Some(a11y_report::NotRun::CapabilityMissing))
        .map(|x| x.reason.clone().unwrap_or_default())
}

fn only_review(r: &Report, id: &str) -> usize {
    let b = findings(r, id);
    assert!(
        b.iter().all(|f| f.outcome == Outcome::Review),
        "{id}: {b:?}"
    );
    b.len()
}

#[test]
fn reversed_order_over_operable_content() {
    let arena = page()
        .open("div")
        .attr("data-reversed", "")
        .open("a")
        .attr("href", "/1")
        .text("Eins")
        .close()
        .open("a")
        .attr("href", "/2")
        .text("Zwei")
        .close()
        .close()
        // Umgekehrt, ohne Bedienbares, aber mit Text: zählt für 1.3.2, die
        // Lesereihenfolge (auditmysite-Korpus `text_and_layout`). Bis 0.21.0
        // galt das als harmlos.
        .open("div")
        .attr("data-reversed", "")
        .open("p")
        .text("a")
        .close()
        .open("p")
        .text("b")
        .close()
        .close()
        .open("div")
        .open("button")
        .attr("data-order", "-1")
        .text("Vor")
        .close()
        .close()
        .close()
        .close()
        .build();
    assert_eq!(
        only_review(&run_full(&Host::new(&arena)), "order/visual-mismatch"),
        3
    );
}

#[test]
fn endless_animation_only_on_the_outermost_element() {
    let arena = page()
        .open("div")
        .attr("data-endlos", "")
        .open("span")
        .attr("data-endlos", "")
        .text("Laufschrift")
        .close()
        .close()
        .close()
        .close()
        .build();
    assert_eq!(
        only_review(&run_full(&Host::new(&arena)), "motion/infinite-animation"),
        1
    );
}

#[test]
fn min_width_over_320_except_tables() {
    let arena = page()
        .open("div")
        .attr("data-min-width", "480")
        .text("Breit")
        .close()
        .open("div")
        .attr("data-min-width", "300")
        .text("Schmal genug")
        .close()
        .open("table")
        .attr("data-min-width", "900")
        .close()
        .close()
        .close()
        .build();
    let r = run_full(&Host::new(&arena));
    assert_eq!(only_review(&r, "reflow/min-width"), 1);
    assert!(findings(&r, "reflow/min-width")[0].message.contains("480"));
}

#[test]
fn clickable_div_without_role() {
    let arena = page()
        // Das „Suchen" auf barrierlab.eu: sieht aus wie ein Knopf.
        .open("div")
        .attr("data-pointer", "")
        .open("span")
        .attr("data-pointer", "")
        .text("Suchen")
        .close()
        .close()
        .open("div")
        .attr("onclick", "ablehnen()")
        .text("Ablehnen")
        .close()
        // Richtig gebaut und Zeiger darin: kein Befund.
        .open("button")
        .open("span")
        .attr("data-pointer", "")
        .text("Senden")
        .close()
        .close()
        .open("div")
        .attr("role", "button")
        .attr("tabindex", "0")
        .attr("data-pointer", "")
        .text("Ok")
        .close()
        .close()
        .close()
        .build();
    let r = run_full(&Host::new(&arena));
    // Das „Ablehnen" mit Inline-onclick meldet die Tier-1-Regel, nicht diese.
    assert_eq!(only_review(&r, "keyboard/pointer-only"), 1);
    assert_eq!(
        findings(&r, "keyboard/click-handler-not-focusable").len(),
        1
    );
}

#[test]
fn covered_control() {
    let arena = page()
        .open("a")
        .attr("href", "/x")
        .attr("data-verdeckt", "")
        .text("Unter der Leiste")
        .close()
        .close()
        .close()
        .build();
    assert_eq!(
        only_review(&run_full(&Host::new(&arena)), "focus/obscured"),
        1
    );
}

#[test]
fn bar_without_scroll_padding() {
    let arena = page()
        .open("header")
        .attr("data-leiste", "")
        .text("Leiste")
        .close()
        .close()
        .close()
        .build();
    let r = run_full(&Host::new(&arena));
    assert_eq!(only_review(&r, "focus/obscured"), 1);
    assert!(
        findings(&r, "focus/obscured")[0]
            .message
            .contains("scroll-padding-top")
    );
}

#[test]
fn targets_too_small_except_in_running_text() {
    let arena = page()
        .open("button")
        .attr("data-size", "16x16")
        .text("x")
        .close()
        .open("button")
        .attr("data-size", "44x44")
        .text("groß")
        .close()
        .open("p")
        .text("Mehr im ")
        .open("a")
        .attr("href", "/g")
        .attr("data-size", "40x14")
        .text("Glossar")
        .close()
        .close()
        .close()
        .close()
        .build();
    assert_eq!(
        only_review(&run_full(&Host::new(&arena)), "targets/size"),
        1
    );
}

#[test]
fn focus_without_indicator_and_unmeasured() {
    let measured = page()
        .open("button")
        .attr("data-fokus", "unsichtbar")
        .text("A")
        .close()
        .open("button")
        .attr("data-fokus", "sichtbar")
        .text("B")
        .close()
        .close()
        .close()
        .build();
    let r = run_full(&Host::new(&measured));
    assert_eq!(only_review(&r, "focus/indicator-missing"), 1);
    assert!(not_run_reason(&r, "focus/indicator-missing").is_none());

    // Nicht gemessen ist nicht bestanden: ein Vermerk, kein Befund.
    let unmeasured = page()
        .open("button")
        .text("A")
        .close()
        .close()
        .close()
        .build();
    let r = run_full(&Host::new(&unmeasured));
    assert!(not_run_reason(&r, "focus/indicator-missing").is_some());
    assert!(findings(&r, "focus/indicator-missing").is_empty());
}

#[test]
fn focus_outline_removed_by_the_author_is_a_failure_unless_a_handler_may_help() {
    let removed = page()
        .open("a")
        .attr("href", "/")
        .attr("data-fokus", "entfernt")
        .text("A")
        .close()
        .open("a")
        .attr("href", "/b")
        .attr("data-fokus", "sichtbar")
        .text("B")
        .close()
        .close()
        .close()
        .build();
    let r = run_full(&Host::new(&removed));
    let f = findings(&r, "focus/indicator-missing");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].outcome, Outcome::Fail);

    // Ein Fokus-Handler kann den Hinweis per Skript setzen: offen, nicht verfehlt.
    let handler = page()
        .open("a")
        .attr("href", "/")
        .attr("data-fokus", "entfernt")
        .attr("onfocus", "mark(this)")
        .text("A")
        .close()
        .close()
        .close()
        .build();
    assert_eq!(
        only_review(&run_full(&Host::new(&handler)), "focus/indicator-missing"),
        1
    );
}

/// Ohne Layout laufen die Heuristiken nicht — und sagen das: je eine
/// `NotRun::CapabilityMissing`-Vermerk mit Grund statt eines stillen Nichts
/// und ohne Befund am Wurzelknoten.
#[test]
fn without_layout_the_heuristics_report_unchecked() {
    let arena = page()
        .open("div")
        .attr("data-reversed", "")
        .attr("data-endlos", "")
        .attr("data-min-width", "999")
        .attr("data-pointer", "")
        .text("Alles")
        .close()
        .close()
        .close()
        .build();
    let mut host = Host::new(&arena);
    host.layout = false;
    let r = run_full(&host);
    for id in [
        "order/visual-mismatch",
        "motion/infinite-animation",
        "motion/long-animation",
        "reflow/min-width",
        "keyboard/pointer-only",
    ] {
        assert!(not_run_reason(&r, id).is_some(), "{id}");
        assert!(findings(&r, id).is_empty(), "{id}");
    }
}

#[test]
fn small_target_with_enough_gap_is_no_finding() {
    // Zwei 16-px-Ziele, 40 px Mittenabstand: Die 24-px-Kreise berühren sich nicht.
    let arena = page()
        .open("button")
        .attr("data-size", "16x16@0,0")
        .text("a")
        .close()
        .open("button")
        .attr("data-size", "16x16@40,0")
        .text("b")
        .close()
        // Zwei 16-px-Ziele, 4 px Lücke (20 px Mittenabstand): zu eng.
        .open("button")
        .attr("data-size", "16x16@0,100")
        .text("c")
        .close()
        .open("button")
        .attr("data-size", "16x16@20,100")
        .text("d")
        .close()
        .close()
        .close()
        .build();
    assert_eq!(
        only_review(&run_full(&Host::new(&arena)), "targets/size"),
        2
    );
}

#[test]
fn checkbox_in_label_has_the_label_as_target() {
    let arena = page()
        .open("label")
        .open("input")
        .attr("type", "checkbox")
        .attr("data-size", "16x16@0,0")
        .close()
        .text("Pause motion")
        .close()
        .open("button")
        .attr("data-size", "44x44@20,0")
        .text("Daneben")
        .close()
        .close()
        .close()
        .build();
    assert_eq!(
        only_review(&run_full(&Host::new(&arena)), "targets/size"),
        0
    );
}

#[test]
fn animated_svg_is_a_motion() {
    let arena = page()
        .open("svg")
        .open("circle")
        .attr("data-endlos", "")
        .close()
        .open("circle")
        .attr("data-endlos", "")
        .close()
        .open("rect")
        .attr("data-endlos", "")
        .close()
        .close()
        .close()
        .close()
        .build();
    assert_eq!(
        only_review(&run_full(&Host::new(&arena)), "motion/infinite-animation"),
        1
    );
}

#[test]
fn with_pause_switch_no_motion_notice() {
    let arena = page()
        .open("span")
        .attr("data-endlos", "")
        .text("*")
        .close()
        .open("label")
        .open("input")
        .attr("type", "checkbox")
        .close()
        .text("Pause motion")
        .close()
        .close()
        .close()
        .build();
    assert_eq!(
        only_review(&run_full(&Host::new(&arena)), "motion/infinite-animation"),
        0
    );
}

/// auditmysite#743 (B6-Umstellung): Mit berechneten Stilen fielen `<area>` und
/// `<audio>` ohne `controls` aus der Sicht, weil das UA-Stylesheet ihnen
/// `display: none` gibt. Korpusfälle `misc_content_checks` und
/// `media_and_visual`.
#[test]
fn ua_display_none_does_not_hide_area_and_audio() {
    let arena = page()
        .open("img")
        .attr("src", "plan.png")
        .attr("alt", "Plan")
        .attr("usemap", "#m")
        .close()
        .open("map")
        .attr("name", "m")
        .open("area")
        .attr("href", "/room1")
        .close()
        .close()
        .open("audio")
        .attr("autoplay", "")
        .attr("src", "/bg.mp3")
        .close()
        .close()
        .close()
        .build();
    let r = run_full(&Host::new(&arena));
    assert_eq!(findings(&r, "images/area-alt-missing").len(), 1);
    assert_eq!(findings(&r, "media/audio-autoplay").len(), 1);
}

// --- Korpusfälle aus casoon/auditmysite#698 (Vergleich 2026-10-05) ---------

/// Die `id`-Attribute der Elemente, an denen `rule` mit `outcome` meldet.
fn findings_at_with(arena: &Arena, r: &Report, rule: &str, outcome: Outcome) -> Vec<String> {
    let node: Vec<String> = r
        .findings
        .iter()
        .filter(|f| f.rule_id == rule && f.outcome == outcome)
        .filter_map(|f| f.location.node.clone())
        .collect();
    a11y_dom::elements(arena)
        .filter(|n| node.contains(&n.id().to_string()))
        .map(|n| n.attr("id").unwrap_or("?").to_string())
        .collect()
}

fn link(b: ArenaBuilder, id: &str, href: &str, size: &str) -> ArenaBuilder {
    b.open("a")
        .attr("id", id)
        .attr("href", href)
        .attr("data-size", size)
        .text(id)
        .close()
}

/// `target_size_equivalent`: 16 × 10 px Links dicht an dicht; „Equivalent"
/// greift nur mit einem sichtbaren, großen Link zum selben Dokument.
#[test]
fn corpus_target_size_equivalent() {
    let mut b = page();
    for (i, (id, href)) in [
        ("eq-small", "/home"),
        ("hidden-only", "/about"),
        ("both-small", "/contact"),
        ("no-eq", "/imprint"),
        ("doc-fragment", "/guide#setup"),
        ("page-fragment", "#setup"),
        ("hash", "#"),
    ]
    .iter()
    .enumerate()
    {
        b = link(b, id, href, &format!("16x10@{},0", i * 16));
    }
    b = link(b, "eq-large", "/home", "48x48@0,100");
    b = link(b, "guide-large", "/guide", "48x48@0,200");
    b = link(b, "contact-klein", "/contact", "16x10@0,300");
    // Gegenstücke, die nicht zählen: unter aria-hidden, inert, außerhalb.
    b = b
        .open("div")
        .attr("aria-hidden", "true")
        .open("a")
        .attr("href", "/about")
        .attr("data-size", "48x48@100,100")
        .text("a")
        .close()
        .close()
        .open("div")
        .attr("inert", "")
        .open("a")
        .attr("href", "/about")
        .attr("data-size", "48x48@200,100")
        .text("b")
        .close()
        .close();
    b = link(b, "about-weg", "/about", "48x48@-9999,0");
    let arena = b.close().close().build();
    let r = run_full(&Host::new(&arena));
    let mut reported = findings_at_with(&arena, &r, "targets/size", Outcome::Review);
    reported.sort();
    assert_eq!(
        reported,
        [
            "both-small",
            "hash",
            "hidden-only",
            "no-eq",
            "page-fragment"
        ]
    );
}

/// `target_size_hidden_neighbours` (auditmysite#705): Nachbarn unter `inert`
/// oder mit `pointer-events: none` engen nicht ein.
#[test]
fn corpus_target_size_hidden_neighbours() {
    let mut b = page();
    b = link(b, "control", "/control", "16x16@0,0");
    b = link(b, "control-n", "/control-next", "48x48@16,0");
    b = link(b, "beside-inert", "/inert", "16x16@0,100");
    b = b
        .open("div")
        .attr("inert", "")
        .open("a")
        .attr("href", "/inert-next")
        .attr("data-size", "48x48@16,100")
        .text("N")
        .close()
        .close();
    b = link(b, "beside-no-pointer", "/no-pointer", "16x16@0,200");
    b = b
        .open("a")
        .attr("href", "/no-pointer-next")
        .attr("data-size", "48x48@16,200")
        .attr("data-no-pointer", "")
        .text("N")
        .close();
    let arena = b.close().close().build();
    let r = run_full(&Host::new(&arena));
    assert_eq!(
        findings_at_with(&arena, &r, "targets/size", Outcome::Review),
        ["control"]
    );
}

/// `target_size_animation` (auditmysite#706): Ein Ziel, das beim Messen noch
/// wächst, bleibt ungemessen statt zu klein.
#[test]
fn corpus_target_size_animation() {
    let mut b = page();
    b = b
        .open("a")
        .attr("id", "slow")
        .attr("href", "/slow")
        .attr("data-size", "12x48@0,0")
        .attr("data-waechst", "")
        .text("Slow intro")
        .close();
    b = link(b, "slow-next", "/slow-next", "48x48@16,0");
    let arena = b.close().close().build();
    let r = run_full(&Host::new(&arena));
    assert!(findings_at_with(&arena, &r, "targets/size", Outcome::Review).is_empty());
    assert_eq!(
        findings_at_with(&arena, &r, "targets/size", Outcome::Untested),
        ["slow"]
    );
}

/// 2.5.5 (AAA): 44 px, ohne Abstandsausnahme; was 2.5.8 schon meldet, nicht
/// doppelt.
#[test]
fn enhanced_target_size() {
    let mut b = page();
    b = link(b, "allein", "/allein", "30x30@0,0");
    b = link(b, "eng-a", "/a", "16x16@0,200");
    b = link(b, "eng-b", "/b", "16x16@16,200");
    b = link(b, "gross", "/gross", "48x48@0,400");
    let arena = b.close().close().build();
    let r = run_full(&Host::new(&arena));
    assert_eq!(
        findings_at_with(&arena, &r, "targets/size-enhanced", Outcome::Review),
        ["allein"]
    );
    let mut eng = findings_at_with(&arena, &r, "targets/size", Outcome::Review);
    eng.sort();
    assert_eq!(eng, ["eng-a", "eng-b"]);
}

/// `text_and_layout` (`div.flex-reorder`): umgeordneter Text ohne
/// Bedienelemente zählt für 1.3.2.
#[test]
fn corpus_reordered_text() {
    let arena = page()
        .open("div")
        .attr("id", "flex-reorder")
        .open("div")
        .attr("data-order", "2")
        .text("First in DOM")
        .close()
        .open("div")
        .attr("data-order", "1")
        .text("Second in DOM but shown first visually")
        .close()
        .close()
        .close()
        .close()
        .build();
    let r = run_full(&Host::new(&arena));
    assert_eq!(
        findings_at_with(&arena, &r, "order/visual-mismatch", Outcome::Review),
        ["flex-reorder"]
    );
}

/// spiegel.de: Teaserkarte mit `flex-row-reverse`, Bild- und Titellink zum
/// selben Artikel — kein Hinweis.
#[test]
fn reversed_card_with_one_target_spiegel_de() {
    let arena = page()
        .open("article")
        .attr("id", "karte")
        .attr("data-reversed", "")
        .open("a")
        .attr("href", "/artikel")
        .text("Bild")
        .close()
        .open("a")
        .attr("href", "/artikel")
        .text("Titel")
        .close()
        .close()
        .close()
        .close()
        .build();
    let r = run_full(&Host::new(&arena));
    assert!(findings_at_with(&arena, &r, "order/visual-mismatch", Outcome::Review).is_empty());
}

/// `no_focus_targets`: `<marquee>` meldet auch ohne gemessenes Layout.
#[test]
fn corpus_marquee_without_layout() {
    let arena = page()
        .open("marquee")
        .attr("id", "laufschrift")
        .text("Breaking news")
        .close()
        .close()
        .close()
        .build();
    let mut host = Host::new(&arena);
    host.layout = false;
    let r = run_full(&host);
    assert_eq!(
        findings_at_with(&arena, &r, "motion/infinite-animation", Outcome::Review),
        ["laufschrift"]
    );
}

/// bundesregierung.de: `cursor: pointer` auf einer Teaserkarte mit Link
/// darin — der Klick landet beim Link.
#[test]
fn card_with_link_is_not_pointer_only_bundesregierung_de() {
    let arena = page()
        .open("div")
        .attr("id", "teaser")
        .attr("class", "bpa-teaser")
        .attr("data-pointer", "")
        .open("h3")
        .text("Überschrift")
        .close()
        .open("a")
        .attr("href", "/artikel")
        .text("Weiterlesen")
        .close()
        .close()
        .close()
        .close()
        .build();
    let r = run_full(&Host::new(&arena));
    assert!(findings_at_with(&arena, &r, "keyboard/pointer-only", Outcome::Review).is_empty());
}

/// bundesregierung.de (mobil): Karussellpunkte mit „roving tabindex" — nur
/// der aktive hat `tabindex="0"`. Die übrigen sind trotzdem Zeigerziele und
/// engen den aktiven ein; alle drei sind zu klein.
#[test]
fn carousel_dots_with_roving_tabindex_bundesregierung_de() {
    let mut b = page();
    for (i, tab) in ["0", "-1", "-1"].iter().enumerate() {
        b = b
            .open("button")
            .attr("id", &format!("slick-slide-control0{i}"))
            .attr("tabindex", tab)
            .attr("data-size", &format!("10x10@{},0", i * 14))
            .text(&format!("{}", i + 1))
            .close();
    }
    let arena = b.close().close().build();
    let r = run_full(&Host::new(&arena));
    let mut reported = findings_at_with(&arena, &r, "targets/size", Outcome::Review);
    reported.sort();
    assert_eq!(
        reported,
        [
            "slick-slide-control00",
            "slick-slide-control01",
            "slick-slide-control02"
        ]
    );
}

/// Ohne eine einzige gemessene Box sind die Zielgrößen ungeprüft; ohne
/// Zeigerziele gibt es nichts zu messen.
#[test]
fn target_size_without_any_box_did_not_run() {
    let links = page()
        .open("a")
        .attr("href", "/a")
        .text("A")
        .close()
        .close()
        .close()
        .build();
    let r = run_full(&Host::new(&links));
    for id in ["targets/size", "targets/size-enhanced"] {
        assert!(not_run_reason(&r, id).is_some(), "{id}");
        assert!(findings(&r, id).is_empty(), "{id}");
    }
    let text = page()
        .open("p")
        .text("Text")
        .close()
        .close()
        .close()
        .build();
    let r = run_full(&Host::new(&text));
    for id in ["targets/size", "targets/size-enhanced"] {
        assert!(not_run_reason(&r, id).is_none(), "{id}");
    }
}

/// `<marquee>` und `onclick` werden auch ohne Layout gemeldet: Die Regel ist
/// dann gelaufen und trägt den Vermerk als Begründung.
#[test]
fn findings_without_layout_keep_the_run_as_ran() {
    let arena = page()
        .open("marquee")
        .text("Ticker")
        .close()
        .open("img")
        .attr("alt", "Suchen")
        .attr("onclick", "s()")
        .close()
        .close()
        .close()
        .build();
    let mut host = Host::new(&arena);
    host.layout = false;
    let r = run_full(&host);
    for id in ["motion/infinite-animation", "keyboard/pointer-only"] {
        let run = r.rule_runs.iter().find(|x| x.rule_id == id).unwrap();
        assert_eq!(run.not_run, None, "{id}");
        assert_eq!(run.findings, 1, "{id}");
        assert!(run.reason.is_some(), "{id}");
    }
}

/// casoon/barrierlab#359: mehr als fünf Sekunden, nicht endlos; genau fünf
/// genügen nicht.
#[test]
fn long_animation_over_five_seconds_is_reviewed_once_per_group() {
    let arena = page()
        .open("div")
        .attr("id", "gruppe")
        .open("span")
        .attr("data-seconds", "6")
        .text("a")
        .close()
        .open("span")
        .attr("data-seconds", "60")
        .text("b")
        .close()
        .close()
        .open("div")
        .open("p")
        .attr("data-seconds", "5")
        .text("c")
        .close()
        .close()
        .close()
        .close()
        .build();
    let r = run_full(&Host::new(&arena));
    assert_eq!(only_review(&r, "motion/long-animation"), 1);
    assert_eq!(
        findings_at_with(&arena, &r, "motion/long-animation", Outcome::Review),
        ["gruppe"]
    );
    assert_eq!(only_review(&r, "motion/infinite-animation"), 0);
}

/// Ein Element steht unter höchstens einer der beiden Kennungen, endlos geht
/// vor.
#[test]
fn long_and_endless_animation_report_an_element_once() {
    let arena = page()
        .open("div")
        .open("p")
        .attr("id", "beides")
        .attr("data-endlos", "")
        .attr("data-seconds", "30")
        .text("a")
        .close()
        .close()
        .open("div")
        .attr("id", "gruppe")
        .open("span")
        .attr("data-endlos", "")
        .text("b")
        .close()
        .open("span")
        .attr("data-endlos", "")
        .text("c")
        .close()
        .open("span")
        .attr("data-seconds", "30")
        .text("d")
        .close()
        .open("span")
        .attr("data-seconds", "30")
        .text("e")
        .close()
        .close()
        .close()
        .close()
        .build();
    let r = run_full(&Host::new(&arena));
    assert_eq!(only_review(&r, "motion/infinite-animation"), 2);
    assert_eq!(only_review(&r, "motion/long-animation"), 0);
}

#[test]
fn long_animation_with_pause_switch_is_quiet() {
    let arena = page()
        .open("p")
        .attr("data-seconds", "60")
        .text("Pulsing")
        .close()
        .open("button")
        .text("Pause animation")
        .close()
        .close()
        .close()
        .build();
    let r = run_full(&Host::new(&arena));
    assert_eq!(only_review(&r, "motion/long-animation"), 0);
}
