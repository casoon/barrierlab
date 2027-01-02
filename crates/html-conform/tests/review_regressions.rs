//! Behaviour pinned through the public `check` API.

#![allow(deprecated)]

use html_conform::{Finding, check};

fn findings(body: &str) -> Vec<Finding> {
    check(&format!(
        "<!doctype html><html lang=en><head><meta charset=utf-8><title>t</title></head><body>{body}</body></html>"
    ))
    .expect("check")
    .findings
}

fn ids(body: &str) -> Vec<String> {
    findings(body).into_iter().map(|f| f.rule_id).collect()
}

fn count(body: &str, rule_id: &str) -> usize {
    ids(body).iter().filter(|id| *id == rule_id).count()
}

#[test]
fn multibyte_characters_in_sizes_are_reported_not_panicked() {
    for sizes in [
        "10µm",
        "\u{a0}10px",
        "µcalc(1px)",
        "(min-width: 1px) \u{a0}10px",
    ] {
        let body = format!("<img alt=x src=a.png srcset=\"a.png 1w\" sizes=\"{sizes}\">");
        assert_eq!(count(&body, "schema.html5"), 1, "{sizes}: {:?}", ids(&body));
    }
}

#[test]
fn multibyte_media_feature_name_is_reported_not_panicked() {
    // Byte 4 of the name, where `min-` would end, is inside a character.
    for media in ["(€€: 1px)", "(größe)", "(ab€: 1px)", "(minü)"] {
        let body = format!("<link rel=stylesheet href=a.css media=\"{media}\">");
        assert_eq!(count(&body, "schema.html5"), 1, "{media}: {:?}", ids(&body));
    }
}

#[test]
fn multibyte_public_identifier_is_reported_not_panicked() {
    // Longer than the prefixes it is compared with, and none of them ends
    // between two characters.
    for start in ["", "a", "ab"] {
        let html = format!(
            "<!DOCTYPE html PUBLIC \"{start}{}\" \"x\"><html lang=en><title>t</title><p>x</p></html>",
            "€".repeat(40)
        );
        assert!(!check(&html).expect("check").findings.is_empty(), "{start}");
    }
}

#[test]
fn every_itemref_token_must_name_an_element() {
    let rule = "assertion.elements.itemref-target-exists";
    assert_eq!(count("<div itemscope itemref=\"gone\"></div>", rule), 1);
    assert_eq!(
        count(
            "<div itemscope itemref=\"a gone\"></div><p id=a itemprop=x>y</p>",
            rule
        ),
        1
    );
    assert_eq!(
        count(
            "<div itemscope itemref=\" a  b \"></div><p id=a itemprop=x>y</p><p id=b itemprop=z>y</p>",
            rule
        ),
        0
    );
}

#[test]
fn nonce_is_allowed_on_every_script_type() {
    for script in [
        "<script type=importmap nonce=a>{}</script>",
        "<script type=speculationrules nonce=a>{\"prefetch\":[]}</script>",
        "<script type=application/ld+json nonce=a>{}</script>",
    ] {
        assert_eq!(ids(script), Vec::<String>::new(), "{script}");
    }
}

#[test]
fn script_attribute_messages_name_the_checked_attributes() {
    for (script, names) in [
        (
            "<script type=importmap referrerpolicy=origin>{}</script>",
            ["crossorigin", "referrerpolicy"],
        ),
        (
            "<script type=speculationrules defer>{\"prefetch\":[]}</script>",
            ["crossorigin", "referrerpolicy"],
        ),
    ] {
        let found = findings(script);
        assert_eq!(found.len(), 1, "{script}: {found:?}");
        for name in names {
            assert!(found[0].message.contains(name), "{}", found[0].message);
        }
    }
}

#[test]
fn integrity_on_non_executing_script_types_is_reported_once() {
    let hash = "sha384-oqVuAfXRKap7fdgcCY5uykM6+R9GqQ8K/uxy9rx7HNQlGYl1kPzQho1wx4JwY8wC";
    for script_type in [
        "importmap",
        "IMPORTMAP",
        "speculationrules",
        "application/ld+json",
    ] {
        let body =
            format!("<script type={script_type} integrity={hash}>{{\"prefetch\":[]}}</script>");
        let found: Vec<_> = ids(&body)
            .into_iter()
            .filter(|id| id.ends_with("integrity"))
            .collect();
        assert_eq!(found.len(), 1, "{script_type}: {:?}", ids(&body));
        assert_eq!(
            ids(&body)
                .iter()
                .filter(|id| id.starts_with("assertion."))
                .count(),
            1,
            "{script_type}: {:?}",
            ids(&body)
        );
    }
}

#[test]
fn template_content_is_its_own_id_scope() {
    let dup = "assertion.ids.duplicate";
    assert_eq!(
        count("<div id=a></div><template><div id=a></div></template>", dup),
        0
    );
    assert_eq!(
        count(
            "<template><div id=a></div></template><template><div id=a></div></template>",
            dup
        ),
        0
    );
    assert_eq!(
        count("<template><div id=a></div><div id=a></div></template>", dup),
        2
    );
    assert_eq!(count("<div id=a></div><div id=a></div>", dup), 2);
}

#[test]
fn a_main_inside_template_is_not_a_second_visible_main() {
    assert_eq!(
        ids("<main>a</main><template><main>b</main></template>"),
        Vec::<String>::new()
    );
    assert_eq!(
        count(
            "<main>a</main><main>b</main>",
            "assertion.elements.multiple-main-visible"
        ),
        1
    );
}

#[test]
fn template_rows_are_not_part_of_the_outer_table() {
    for body in [
        "<table><tr><td>a</td></tr><template><tr><td colspan=3>b</td></tr></template></table>",
        "<table><colgroup><col></colgroup><tr><td>a</td></tr><template><tr><td>b</td><td>c</td></tr></template></table>",
    ] {
        assert_eq!(ids(body), Vec::<String>::new(), "{body}");
    }
    assert_eq!(
        count(
            "<template><table><tr><td>a</td><td colspan=5>b</td></tr></table></template>",
            "tables.integrity"
        ),
        1
    );
}

#[test]
fn headers_must_name_a_th_of_the_same_table_node() {
    // Both tables have the same string value.
    let body = "<table><tr><th id=a>x</th></tr></table>\
                <table><tr><td headers=a>x</td></tr></table>";
    assert_eq!(
        count(body, "assertion.tables.headers-ref-th"),
        1,
        "{:?}",
        ids(body)
    );
}

#[test]
fn one_finding_per_redundant_role_and_script_type() {
    for body in [
        "<dialog role=dialog></dialog>",
        "<figure role=figure></figure>",
        "<s role=deletion>a</s>",
        "<button role=button>a</button>",
        "<a href=a role=link>a</a>",
        "<table><tbody role=rowgroup><tr><td>a</td></tr></tbody></table>",
        "<ul><li role=listitem>a</li></ul>",
        "<select role=listbox multiple><option>a</option></select>",
        "<script type=text/javascript></script>",
        "<input type=range aria-label=a max=2 aria-valuemax=2>",
        "<meter value=1 aria-valuemin=0></meter>",
    ] {
        let found = findings(body);
        assert_eq!(found.len(), 1, "{body}: {found:?}");
    }
}

#[test]
fn javascript_types_are_compared_case_insensitively() {
    for script_type in [
        "TEXT/JAVASCRIPT",
        "Text/EcmaScript",
        "APPLICATION/JAVASCRIPT",
    ] {
        let body = format!("<script type={script_type} src=a.js></script>");
        assert_eq!(
            ids(&body),
            ["assertion.elements.script-type-text-javascript-unnecessary"],
            "{script_type}"
        );
    }
    assert_eq!(
        count(
            "<script type=TEXT/JAVASCRIPT defer></script>",
            "assertion.elements.script-inline-no-async-defer"
        ),
        1
    );
}

#[test]
fn legend_must_not_be_named() {
    for attribute in ["aria-label", "aria-labelledby", "aria-braillelabel"] {
        let body = format!("<p id=a>b</p><fieldset><legend {attribute}=a>Name</legend></fieldset>");
        let rule = format!("assertion.naming-prohibited.no-{attribute}");
        assert_eq!(count(&body, &rule), 1, "{attribute}: {:?}", ids(&body));
    }
    assert_eq!(
        ids("<fieldset><legend>Name</legend></fieldset>"),
        Vec::<String>::new()
    );
}

#[test]
fn script_language_javascript_needs_a_matching_type() {
    let error = "assertion.elements.script-language-javascript-type";
    let obsolete = "assertion.elements.script-language-obsolete";
    for (attributes, errors) in [
        ("language=JavaScript type=text/plain", 1),
        ("language=jAvAsCrIpT type=Text/Plain", 1),
        ("language=JavaScript type=module", 1),
        ("language=JavaScript type=\"\"", 1),
        ("language=JavaScript", 0),
        ("language=JavaScript type=text/javascript", 0),
        ("language=JAVASCRIPT type=Text/JavaScript", 0),
        ("language=vbscript type=text/plain", 0),
    ] {
        let body = format!("<script {attributes}></script>");
        assert_eq!(
            count(&body, error),
            errors,
            "{attributes}: {:?}",
            ids(&body)
        );
        assert_eq!(count(&body, obsolete), 1, "{attributes}: {:?}", ids(&body));
    }
    assert_eq!(count("<script type=text/plain></script>", error), 0);
}

#[test]
fn first_button_child_of_select_must_not_have_a_role() {
    let error = "assertion.elements.select-button-no-role";
    let unnecessary = "assertion.roles.unnecessary-button";

    let body = "<select><button role=button>Pick one</button><option>Alpha</option></select>";
    assert_eq!(count(body, error), 1, "{:?}", ids(body));
    assert_eq!(count(body, unnecessary), 1, "{:?}", ids(body));

    // The `aria-label` finding does not hide the one for `role`.
    let body = "<select><button role=button aria-label=a>b</button><option>Alpha</option></select>";
    assert_eq!(count(body, error), 1, "{:?}", ids(body));

    assert_eq!(
        ids("<select><button>Pick one</button><option>Alpha</option></select>"),
        Vec::<String>::new()
    );
    assert_eq!(ids("<button role=button>a</button>"), [unnecessary]);
}

#[test]
fn heading_skip_uses_computed_levels() {
    let rule = "assertion.headings.skip-level-h1-to-h3";
    assert_eq!(count("<h1>a</h1><h3>b</h3>", rule), 1);
    // The second h1 has computed level 2.
    assert_eq!(
        count(
            "<h1>a</h1><div headingoffset=1><h1>b</h1></div><h3>c</h3>",
            rule
        ),
        0
    );
    // This h3 has computed level 4.
    assert_eq!(
        count("<h1>a</h1><div headingoffset=1><h3>c</h3></div>", rule),
        0
    );
    // headingreset stops the offset: the h3 has computed level 3 again.
    assert_eq!(
        count(
            "<h1>a</h1><div headingoffset=1><div headingreset><h3>c</h3></div></div>",
            rule
        ),
        1
    );
    assert_eq!(
        count("<h1>a</h1><div headingoffset=0><h3>c</h3></div>", rule),
        1
    );
}

#[test]
fn charset_declaration_must_end_within_the_first_1024_bytes() {
    let page = |end: usize| {
        let meta = "<meta charset=utf-8>";
        let start = "<!doctype html><!--";
        let padding = "x".repeat(end - meta.len() - start.len() - "-->".len());
        format!("{start}{padding}-->{meta}<title>t</title>")
    };
    let late = |html: &str| {
        check(html)
            .expect("check")
            .findings
            .iter()
            .any(|f| f.message.contains("1024"))
    };
    assert!(!late(&page(1024)));
    assert!(late(&page(1025)));
}

#[test]
fn media_queries_reject_prefixed_ranges_and_accept_the_x_unit() {
    let media = |query: &str| {
        let link = format!("<link rel=stylesheet href=a.css media=\"{query}\">");
        count(&link, "schema.html5")
    };
    assert_eq!(media("(min-width > 400px)"), 1);
    assert_eq!(media("(100px < max-width < 400px)"), 1);
    assert_eq!(media("(width > 400px)"), 0);
    assert_eq!(media("(min-resolution: 2x)"), 0);
}

#[test]
fn language_extension_singletons_and_subtags_are_alphanumeric() {
    let lang = |tag: &str| count(&format!("<p lang=\"{tag}\">a</p>"), "schema.html5");
    assert_eq!(lang("en-$-foo"), 1);
    assert_eq!(lang("en-a-$$"), 1);
    assert_eq!(lang("en-a-foo"), 0);
}

#[test]
fn decorative_img_with_presentation_or_none_role_and_empty_alt_needs_no_name() {
    let rule = "assertion.img-role-needs-accessible-name.has-name";
    assert_eq!(
        count(
            "<img id=\"pic\" src=\"icon.png\" role=\"presentation\" alt=\"\">",
            rule
        ),
        0
    );
    assert_eq!(
        count(
            "<img id=\"pic\" src=\"icon.png\" role=\"none\" alt=\"\">",
            rule
        ),
        0
    );
    assert_eq!(
        count(
            "<img id=\"pic\" src=\"icon.png\" role=\"img\" alt=\"\">",
            rule
        ),
        1
    );
}
