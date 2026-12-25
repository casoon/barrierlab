//! Der Katalog deckt jede erzeugbare Kennung genau einmal ab, und die
//! Regelreferenz der Doku listet dieselbe Menge.

use std::collections::{BTreeSet, HashSet};

use a11y_rules::{
    catalogue, meta_for, rendering_metas, semantics_metas, structure_metas, stylesheet_metas,
};

fn declared_ids() -> Vec<&'static str> {
    [
        structure_metas(),
        semantics_metas(),
        rendering_metas(),
        stylesheet_metas(),
    ]
    .iter()
    .flat_map(|metas| metas.iter())
    .flat_map(|m| m.ids.iter().copied())
    .collect()
}

#[test]
fn every_declared_id_appears_exactly_once() {
    let catalogue_ids: Vec<&str> = catalogue()
        .iter()
        .flat_map(|m| m.ids.iter().copied())
        .collect();
    let unique: HashSet<&str> = catalogue_ids.iter().copied().collect();
    assert_eq!(
        unique.len(),
        catalogue_ids.len(),
        "Kennung doppelt im Katalog"
    );
    assert_eq!(catalogue_ids, declared_ids());
}

#[test]
fn lookup_finds_every_id_and_nothing_else() {
    for id in declared_ids() {
        assert!(meta_for(id).is_some_and(|m| m.ids.contains(&id)), "{id}");
    }
    assert!(meta_for("no/such-rule").is_none());
}

#[test]
fn rule_reference_page_lists_the_catalogue_ids() {
    let page = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/a11y/reference/regeln.mdx"
    ))
    .unwrap();
    let generated = page
        .split("generiert:anfang")
        .nth(1)
        .and_then(|rest| rest.split("generiert:ende").next())
        .expect("Marker generiert:anfang/ende fehlen");
    let on_page: BTreeSet<&str> = generated
        .lines()
        .filter_map(|l| l.strip_prefix("| `"))
        .filter_map(|l| l.split('`').next())
        .collect();
    let in_catalogue: BTreeSet<&str> = declared_ids().into_iter().collect();
    let hint = "neu erzeugen mit `cargo run --manifest-path examples/a11y/Cargo.toml`";
    let missing: Vec<_> = in_catalogue.difference(&on_page).collect();
    let extra: Vec<_> = on_page.difference(&in_catalogue).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "Seite und Katalog weichen ab ({hint}); fehlt auf der Seite: {missing:?}; zu viel: {extra:?}"
    );
}

#[cfg(feature = "serde")]
#[test]
fn meta_is_serialisable() {
    fn assert_serialize<T: serde::Serialize>() {}
    assert_serialize::<a11y_rules::Meta>();
}

#[test]
fn primary_wcag_and_level_cover_catalogue_consistently() {
    use a11y_report::WcagLevel;
    use a11y_rules::{primary_wcag_of, wcag_level_of};

    for meta in catalogue() {
        if meta.wcag.is_empty() {
            assert_eq!(meta.primary_wcag, None, "{:?}", meta.ids);
            assert_eq!(meta.level(), None, "{:?}", meta.ids);
        } else if meta.wcag.len() == 1 {
            assert_eq!(meta.primary_wcag, Some(meta.wcag[0]), "{:?}", meta.ids);
            assert!(meta.level().is_some(), "{:?}", meta.ids);
        } else if let Some(primary) = meta.primary_wcag {
            assert!(
                meta.wcag.contains(&primary),
                "primary_wcag {primary} not in wcag {:?} for {:?}",
                meta.wcag,
                meta.ids
            );
            assert!(WcagLevel::of_criterion(primary).is_some(), "{primary}");
        }

        for &id in meta.ids {
            let primary = primary_wcag_of(id);
            if meta.wcag.is_empty() {
                assert_eq!(primary, None, "best-practice id {id} must have None");
                assert_eq!(wcag_level_of(id), None, "{id}");
            } else {
                let c = primary.unwrap_or_else(|| panic!("id {id} missing primary_wcag_of"));
                assert!(
                    meta.wcag.contains(&c),
                    "primary_wcag_of({id}) = {c} not in {:?}",
                    meta.wcag
                );
                assert_eq!(wcag_level_of(id), WcagLevel::of_criterion(c), "{id}");
            }
        }
    }

    // Spot-check multi-criterion & multi-ID overrides (barrierlab#278)
    assert_eq!(primary_wcag_of("headings/empty"), Some("2.4.6"));
    assert_eq!(wcag_level_of("headings/empty"), Some(WcagLevel::AA));
    assert_eq!(primary_wcag_of("headings/none"), Some("2.4.1"));
    assert_eq!(primary_wcag_of("landmarks/main-missing"), Some("2.4.1"));
    assert_eq!(primary_wcag_of("forms/label-missing"), Some("3.3.2"));
    assert_eq!(primary_wcag_of("links/name-missing"), Some("4.1.2"));
    assert_eq!(primary_wcag_of("manual/timing"), Some("2.2.1"));
    // Bewusst ohne Kriterium (barrierlab#294): Best Practice bzw. Abdeckungshinweis.
    for id in [
        "landmarks/not-top-level",
        "landmarks/banner-duplicate",
        "landmarks/contentinfo-duplicate",
        "landmarks/content-outside",
        "aria/role-redundant",
        "lists/role-redundant",
        "patterns/tooltip-unreferenced",
        "frames/cross-origin",
    ] {
        assert_eq!(primary_wcag_of(id), None, "{id}");
        assert_eq!(wcag_level_of(id), None, "{id}");
    }
    assert_eq!(primary_wcag_of("no/such-rule"), None);
}

/// Der Schnellstart gibt sich als das Beispiel aus den Crate-Docs aus; seine
/// Zahl kommt deshalb aus demselben Lauf.
#[test]
fn quickstart_states_the_current_number_of_rules_not_run() {
    let doc = a11y_dom::Arena::builder()
        .open("html")
        .open("body")
        .open("img")
        .attr("src", "logo.png")
        .close()
        .close()
        .close()
        .build();
    let expected = format!(
        "assert_eq!(report.summary.rules_not_run, {});",
        a11y_rules::run(&doc).summary.rules_not_run
    );
    let page = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/a11y/getting-started/schnellstart.md"
    ))
    .unwrap();
    assert!(page.contains(&expected), "{expected}");
}
