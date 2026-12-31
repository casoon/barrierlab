//! `queryBinding="xslt2"`/`"xpath2"`: the schema's expressions run in XPath 2.0 mode of
//! `xpath-eval` (casoon/barrierlab#62, slice 6). Self-written schema and document; the
//! constructs are the ones the EN 16931 validation Schematron uses (`xpath-eval`'s
//! `CONFORMANCE.md`).

#![cfg(feature = "xpath2")]

mod support;

use schematron_engine::{SchematronEvalError, evaluate, parse};
use support::RoxmlDoc;

const INVOICE: &str = r#"<Invoice xmlns:cbc="urn:cbc" xmlns:cac="urn:cac">
    <cbc:DocumentCurrencyCode>eur</cbc:DocumentCurrencyCode>
    <cac:Line><cbc:ID> 1 </cbc:ID><cbc:Amount>10.10</cbc:Amount></cac:Line>
    <cac:Line><cbc:ID>2</cbc:ID><cbc:Amount>20.20</cbc:Amount></cac:Line>
    <cac:Line><cbc:ID>3</cbc:ID><cbc:Amount>0.1</cbc:Amount></cac:Line>
    <cbc:PayableAmount>30.40</cbc:PayableAmount>
</Invoice>"#;

fn schema(binding: &str, body: &str) -> String {
    format!(
        r#"<schema xmlns="http://purl.oclc.org/dsdl/schematron" queryBinding="{binding}">
            <ns prefix="cbc" uri="urn:cbc"/><ns prefix="cac" uri="urn:cac"/>
            {body}
        </schema>"#
    )
}

fn messages(binding: &str, body: &str) -> Result<Vec<String>, SchematronEvalError> {
    let schema = parse(&schema(binding, body)).unwrap();
    let doc = RoxmlDoc::parse(INVOICE);
    evaluate(&schema, &doc).map(|reports| reports.into_iter().map(|r| r.message).collect())
}

// ISO Schematron 2016, section 5.4.4 (queryBinding): `xslt2` and `xpath2` select XPath 2.0.
#[test]
fn xslt2_and_xpath2_run_in_xpath_2_0_mode() {
    for binding in ["xslt2", "xpath2", "XSLT2"] {
        let found = messages(
            binding,
            r#"<pattern><rule context="/Invoice">
                <assert test="upper-case(cbc:DocumentCurrencyCode) = 'EUR'">a</assert>
                <assert test="exists(cac:Line)">b</assert>
                <assert test="every $l in cac:Line satisfies string-length(normalize-space($l/cbc:ID)) = 1">c</assert>
                <assert test="(1, 2, 3) = 2">d</assert>
            </rule></pattern>"#,
        )
        .unwrap();
        assert_eq!(found, Vec::<String>::new(), "{binding}");
    }
}

// The same expression under queryBinding xslt is XPath 1.0 and fails there.
#[test]
fn xslt_binding_stays_xpath_1_0() {
    let error = messages(
        "xslt",
        r#"<pattern><rule context="/Invoice"><assert test="exists(cac:Line)">x</assert></rule></pattern>"#,
    )
    .unwrap_err();
    assert!(matches!(error, SchematronEvalError::Eval(_)), "{error}");
}

// XPath 2.0 section 3.2.1.1: a path step may be an expression (`cac:Line/(cbc:ID)`), and
// a rule context is matched like an XSLT pattern, anywhere in the document.
#[test]
fn rule_contexts_are_patterns() {
    let found = messages(
        "xslt2",
        r#"<pattern>
            <rule context="cbc:ID | cbc:Amount"><report test="true()">leaf <name/></report></rule>
        </pattern>
        <pattern><rule context="/Invoice/cac:Line/(cbc:Amount)"><report test="true()">amount</report></rule></pattern>
        <pattern><rule context="//cac:Line[2]"><report test="true()">second</report></rule></pattern>"#,
    )
    .unwrap();
    assert_eq!(found.iter().filter(|m| m.starts_with("leaf")).count(), 6);
    assert_eq!(found.iter().filter(|m| *m == "amount").count(), 3);
    assert_eq!(found.iter().filter(|m| *m == "second").count(), 1);
}

// F&O 6.2: xs:decimal arithmetic is exact (0.1 + 0.2 = 0.3), unlike the 1.0 number.
// A `let` keeps its sequence and type: `xs:decimal` is not turned into a double.
#[test]
fn let_variables_are_sequences_with_their_types() {
    let found = messages(
        "xslt2",
        r#"<let name="total" value="sum(for $a in //cac:Line/cbc:Amount return xs:decimal($a))"/>
        <pattern><rule context="/Invoice">
            <let name="amounts" value="cac:Line/cbc:Amount"/>
            <let name="payable" value="xs:decimal(cbc:PayableAmount)"/>
            <assert test="$total = $payable">total <value-of select="$total"/> differs from <value-of select="$payable"/></assert>
            <assert test="xs:decimal('0.1') + xs:decimal('0.2') = xs:decimal('0.3')">decimal</assert>
            <report test="count($amounts) = 3">lines: <value-of select="$amounts"/></report>
        </rule></pattern>"#,
    )
    .unwrap();
    // 10.10 + 20.20 + 0.1 = 30.40 exactly, so no assert fires; the sequence is joined by spaces.
    assert_eq!(found, ["lines: 10.10 20.20 0.1"]);
}

// F&O 7.6.2 fn:matches and 7.6.3 fn:replace, 7.4.5 fn:string-join.
#[test]
fn regular_expressions_and_string_functions() {
    let found = messages(
        "xslt2",
        r#"<pattern><rule context="/Invoice">
            <assert test="matches(cbc:PayableAmount, '^[0-9]+\.[0-9]{2}$')">pattern</assert>
            <report test="true()"><value-of select="replace(cbc:PayableAmount, '\.', ',')"/> <value-of select="string-join(cac:Line/normalize-space(cbc:ID), '+')"/></report>
        </rule></pattern>"#,
    )
    .unwrap();
    assert_eq!(found, ["30,40 1+2+3"]);
}

// A construct `xpath-eval` does not implement is an error that says so, never a pass:
// the schema is not silently run without that check.
#[test]
fn unsupported_features_are_reported_not_skipped() {
    let error = messages(
        "xslt2",
        r#"<pattern><rule context="/Invoice"><assert test="format-number(1, '0') = '1'">x</assert></rule></pattern>"#,
    )
    .unwrap_err();
    assert!(error.is_unsupported(), "{error}");
    assert!(error.to_string().contains("format-number"), "{error}");
}

// XPath 2.0 syntax errors keep the parse error variant.
#[test]
fn syntax_errors_are_parse_errors() {
    let error = messages(
        "xslt2",
        r#"<pattern><rule context="/Invoice"><assert test="1 +">x</assert></rule></pattern>"#,
    )
    .unwrap_err();
    assert!(matches!(error, SchematronEvalError::Parse(_)), "{error}");
}

// A rule context that selects values instead of nodes is an error, as in XPath 1.0 mode.
#[test]
fn context_must_select_nodes() {
    let error = messages(
        "xslt2",
        r#"<pattern><rule context="1 + 1"><assert test="true()">x</assert></rule></pattern>"#,
    )
    .unwrap_err();
    assert!(
        matches!(error, SchematronEvalError::ContextNotNodeSet { .. }),
        "{error}"
    );
}

const XSL: &str = r#"xmlns:xsl="http://www.w3.org/1999/XSL/Transform""#;

fn with_functions(functions: &str, test: &str) -> String {
    format!(
        r#"<ns prefix="u" uri="utils"/>{functions}
        <pattern><rule context="/Invoice"><assert test="{test}">failed</assert></rule></pattern>"#
    )
}

// Peppol and XRechnung declare helper functions with `xsl:function` (check sums, IBAN). A call
// runs the body: parameters, variables, `xsl:sequence`, `xsl:choose`, `xsl:if`, `xsl:value-of`.
#[test]
fn xsl_functions_run() {
    let functions = format!(
        r#"<xsl:function {XSL} name="u:twice" as="xs:integer">
            <xsl:param name="n" as="xs:integer"/>
            <xsl:variable name="doubled" select="$n * 2"/>
            <xsl:sequence select="$doubled"/>
        </xsl:function>
        <xsl:function {XSL} name="u:sign" as="xs:string">
            <xsl:param name="n"/>
            <xsl:choose>
                <xsl:when test="$n &lt; 0"><xsl:sequence select="'negative'"/></xsl:when>
                <xsl:when test="$n = 0"><xsl:text>zero</xsl:text></xsl:when>
                <xsl:otherwise>
                    <xsl:if test="$n &gt; 100"><xsl:value-of select="'big'"/></xsl:if>
                    <xsl:if test="$n &lt;= 100"><xsl:value-of select="('posi', 'tive')" separator=""/></xsl:if>
                </xsl:otherwise>
            </xsl:choose>
        </xsl:function>
        <xsl:function {XSL} name="u:numerals" as="xs:string">
            <xsl:param name="s" as="xs:string"/>
            <xsl:variable name="allowed">0123456789</xsl:variable>
            <xsl:sequence select="translate($s, translate($s, $allowed, ''), '')"/>
        </xsl:function>"#
    );
    let parsed = parse(&schema("xslt2", &with_functions(&functions, "true()"))).unwrap();
    assert_eq!(parsed.xslt_functions, ["u:twice", "u:sign", "u:numerals"]);
    assert!(parsed.functions.iter().all(|f| f.unsupported.is_none()));
    // The arguments are nodes and sequences too: atomized and converted to the declared type.
    for test in [
        "u:twice(2) = 4",
        "u:twice(cac:Line[2]/cbc:ID) = 4",
        "u:sign(-1) = 'negative'",
        "u:sign(0) = 'zero'",
        "u:sign(5) = 'positive'",
        "u:sign(500) = 'big'",
        "u:numerals('a1b2c3') = '123'",
        "u:numerals(cbc:PayableAmount) = '3040'",
    ] {
        let found = messages("xslt2", &with_functions(&functions, test)).unwrap();
        assert_eq!(found, Vec::<String>::new(), "{test}");
    }
    // A wrong result is a failed assertion, so the passes above are not vacuous.
    let found = messages("xslt2", &with_functions(&functions, "u:twice(2) = 5")).unwrap();
    assert_eq!(found, ["failed"]);
}

// `xsl:value-of` and `xsl:text` make a text node in XSLT 2.0, so a function's declared type
// converts their result like `xs:untypedAtomic` (XPath 2.0 3.1.5.2): "true" becomes the boolean
// true. PINT A-NZ 1.1.3 (OpenPeppol) declares `u:abn`, `u:gln` and `u:slack` this way.
#[test]
fn xsl_value_of_result_converts_to_the_declared_type() {
    let functions = format!(
        r#"<xsl:function {XSL} name="u:within" as="xs:boolean">
            <xsl:param name="a" as="xs:decimal"/>
            <xsl:param name="b" as="xs:decimal"/>
            <xsl:value-of select="abs($a - $b) &lt;= 0.02"/>
        </xsl:function>
        <xsl:function {XSL} name="u:yes" as="xs:boolean"><xsl:text>true</xsl:text></xsl:function>
        <xsl:function {XSL} name="u:count" as="xs:integer"><xsl:value-of select="count(cac:Line)"/></xsl:function>
        <xsl:function {XSL} name="u:three" as="xs:integer"><xsl:value-of select="3"/></xsl:function>
        <xsl:function {XSL} name="u:maybe" as="xs:boolean"><xsl:text>maybe</xsl:text></xsl:function>"#
    );
    for test in [
        "u:within(30.40, 30.41)",
        "not(u:within(30.40, 30.50))",
        "u:yes()",
        "u:three() + 1 = 4",
    ] {
        let found = messages("xslt2", &with_functions(&functions, test)).unwrap();
        assert_eq!(found, Vec::<String>::new(), "{test}");
    }
    let found = messages("xslt2", &with_functions(&functions, "u:within(1, 2)")).unwrap();
    assert_eq!(found, ["failed"]);
    // A text that is not a boolean is still an error, not a silent false.
    assert!(messages("xslt2", &with_functions(&functions, "u:maybe()")).is_err());
}

// A function body sees the global `<let>`s (schema- and pattern-level), not a rule's, and has no
// context item: a path in it is the dynamic error XPDY0002, not a lookup in some document node.
#[test]
fn xsl_function_scope() {
    let functions = format!(
        r#"<xsl:function {XSL} name="u:limit" as="xs:integer"><xsl:sequence select="$limit"/></xsl:function>
        <xsl:function {XSL} name="u:rule" as="xs:integer"><xsl:sequence select="$inrule"/></xsl:function>
        <xsl:function {XSL} name="u:path" as="xs:string"><xsl:sequence select="string(cbc:PayableAmount)"/></xsl:function>"#
    );
    let schema = |test: &str| {
        format!(
            r#"<ns prefix="u" uri="utils"/>{functions}
            <let name="limit" value="7"/>
            <pattern><let name="local" value="8"/><rule context="/Invoice"><let name="inrule" value="9"/>
                <assert test="{test}">failed</assert></rule></pattern>"#
        )
    };
    assert_eq!(
        messages("xslt2", &schema("u:limit() = 7")).unwrap(),
        Vec::<String>::new()
    );
    let error = messages("xslt2", &schema("u:rule() = 9")).unwrap_err();
    assert!(error.to_string().contains("XPST0008"), "{error}");
    let error = messages("xslt2", &schema("u:path() = '30.40'")).unwrap_err();
    assert!(error.to_string().contains("XPDY0002"), "{error}");
}

// A recursive function runs; a call nested beyond the limit is an error, not a stack overflow.
#[test]
fn xsl_function_recursion_is_limited() {
    let functions = format!(
        r#"<xsl:function {XSL} name="u:sum-to" as="xs:integer">
            <xsl:param name="n" as="xs:integer"/>
            <xsl:sequence select="if ($n = 0) then 0 else $n + u:sum-to($n - 1)"/>
        </xsl:function>"#
    );
    let found = messages("xslt2", &with_functions(&functions, "u:sum-to(10) = 55")).unwrap();
    assert_eq!(found, Vec::<String>::new());
    let deepest = xpath_eval::MAX_FUNCTION_DEPTH - 1;
    let found = messages(
        "xslt2",
        &with_functions(&functions, &format!("u:sum-to({deepest}) > 0")),
    )
    .unwrap();
    assert_eq!(found, Vec::<String>::new());
    let error = messages("xslt2", &with_functions(&functions, "u:sum-to(100000) > 0")).unwrap_err();
    assert!(!error.is_unsupported(), "{error}");
    assert!(error.to_string().contains("FOER0000"), "{error}");
}

// Argument and result types follow the function conversion rules: a value that does not fit is
// XPTY0004, a wrong arity is an unknown function.
#[test]
fn xsl_function_types_are_checked() {
    let functions = format!(
        r#"<xsl:function {XSL} name="u:len" as="xs:integer">
            <xsl:param name="s" as="xs:string"/>
            <xsl:sequence select="string-length($s)"/>
        </xsl:function>
        <xsl:function {XSL} name="u:bad" as="xs:integer"><xsl:sequence select="'text'"/></xsl:function>"#
    );
    let run = |test: &str| messages("xslt2", &with_functions(&functions, test));
    assert_eq!(run("u:len('abc') = 3").unwrap(), Vec::<String>::new());
    assert_eq!(
        run("u:len(cbc:PayableAmount) = 5").unwrap(),
        Vec::<String>::new()
    );
    for test in [
        "u:len(5) = 1",
        "u:len(('a', 'b')) = 1",
        "u:len(()) = 1",
        "u:bad() = 1",
    ] {
        let error = run(test).unwrap_err();
        assert!(error.to_string().contains("XPTY0004"), "{test}: {error}");
    }
    let error = run("u:len('a', 'b') = 1").unwrap_err();
    assert!(error.to_string().contains("XPST0017"), "{error}");
    // A function the schema does not declare stays what it is: an unknown function.
    let error = run("u:nothing(2) = 4").unwrap_err();
    assert!(!error.is_unsupported(), "{error}");
}

// What the interpreter does not run is reported as unsupported, with the construct named, and
// only when the function is called.
#[test]
fn xsl_function_with_unsupported_instruction_is_not_run() {
    let functions = format!(
        r#"<xsl:function {XSL} name="u:loop" as="xs:integer">
            <xsl:param name="n"/>
            <xsl:for-each select="1 to 3"><xsl:sequence select="."/></xsl:for-each>
        </xsl:function>"#
    );
    let schema_text = with_functions(&functions, "u:loop(1) = 1");
    let parsed = parse(&schema("xslt2", &schema_text)).unwrap();
    assert!(
        parsed.functions[0]
            .unsupported
            .as_deref()
            .unwrap()
            .contains("xsl:for-each")
    );
    let error = messages("xslt2", &schema_text).unwrap_err();
    assert!(error.is_unsupported(), "{error}");
    assert!(error.to_string().contains("u:loop"), "{error}");
    assert!(error.to_string().contains("xsl:for-each"), "{error}");
    // Not called: nothing happens.
    let found = messages("xslt2", &with_functions(&functions, "true()")).unwrap();
    assert_eq!(found, Vec::<String>::new());
}

// A pattern with `<let>`s and no rule declares variables for the whole schema (XRechnung's
// `common.sch`), a pattern with rules keeps its `<let>`s to itself, and a rule context reads the
// variables in scope.
#[test]
fn variable_patterns_and_variables_in_contexts() {
    let found = messages(
        "xslt2",
        r#"<pattern id="vars"><let name="wanted" value="'cac:Line'"/><let name="count" value="3"/></pattern>
        <pattern><let name="own" value="1"/>
            <rule context="/Invoice[$count = 3]"><assert test="$wanted = 'cac:Line'">global</assert></rule></pattern>
        <pattern><rule context="/Invoice[$count = 4]"><assert test="false()">never</assert></rule></pattern>"#,
    )
    .unwrap();
    assert_eq!(found, Vec::<String>::new());
    // The variable of a pattern with a rule is not visible in another pattern.
    let error = messages(
        "xslt2",
        r#"<pattern><let name="own" value="1"/><rule context="/Invoice"><assert test="true()">a</assert></rule></pattern>
        <pattern><rule context="/Invoice"><assert test="$own = 1">b</assert></rule></pattern>"#,
    )
    .unwrap_err();
    assert!(error.to_string().contains("XPST0008"), "{error}");
}

// Regression R1: equal-length `<name path="..."/>` expressions in both xslt and xslt2.
#[test]
fn name_path_equal_length_works_in_xslt_and_xslt2() {
    let doc = RoxmlDoc::parse("<r><a/><b/><c/></r>");
    for binding in ["xslt", "xslt2"] {
        let s = parse(&format!(
            r#"<schema xmlns="http://purl.oclc.org/dsdl/schematron" queryBinding="{binding}">
                <pattern>
                    <rule context="r">
                        <assert test="false()"><name path="a"/> <name path="b"/> <name path="c"/></assert>
                    </rule>
                </pattern>
            </schema>"#
        ))
        .unwrap();
        let reports = evaluate(&s, &doc).unwrap();
        assert_eq!(reports.len(), 1, "{binding}");
        assert_eq!(reports[0].message, "a b c", "{binding}");
    }
}

// Regression R2 & R3: abstract pattern parameter substitution inside string literals and before `:`.
#[test]
fn abstract_pattern_substitutes_inside_strings_and_qname_prefixes() {
    let s = parse(
        r#"<schema xmlns="http://purl.oclc.org/dsdl/schematron" queryBinding="xslt2">
            <ns prefix="p" uri="urn:p"/>
            <pattern abstract="true" id="tpl">
                <rule context="$ns:$el">
                    <assert test="@typ = '$wert'">wrong typ</assert>
                </rule>
            </pattern>
            <pattern is-a="tpl" id="inst">
                <param name="ns" value="p"/>
                <param name="el" value="r"/>
                <param name="wert" value="x"/>
            </pattern>
        </schema>"#,
    )
    .unwrap();

    let ok_doc = RoxmlDoc::parse(r#"<p:r xmlns:p="urn:p" typ="x"/>"#);
    assert!(evaluate(&s, &ok_doc).unwrap().is_empty());

    let bad_doc = RoxmlDoc::parse(r#"<p:r xmlns:p="urn:p" typ="y"/>"#);
    let reports = evaluate(&s, &bad_doc).unwrap();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].message, "wrong typ");
}

// Regression R5 & R6: `xsl:function` sees `<let>`s from schema, active phase, and all active
// patterns, updated live as each `<let>` is evaluated in sequence without stale leftovers.
#[test]
fn xsl_function_globals_cover_active_patterns_and_live_let_evaluation() {
    let doc = RoxmlDoc::parse("<r/>");
    let fn_decl = format!(
        r#"<ns prefix="f" uri="urn:f"/>
        <xsl:function {XSL} name="f:g" as="xs:integer"><xsl:sequence select="$v"/></xsl:function>"#
    );

    // R5: pattern p1 declares v=7, pattern p2 calls f:g().
    let s_r5 = parse(&format!(
        r#"<schema xmlns="http://purl.oclc.org/dsdl/schematron" queryBinding="xslt2">
            {fn_decl}
            <pattern id="p1">
                <let name="v" value="7"/>
                <rule context="r"><assert test="true()">ok</assert></rule>
            </pattern>
            <pattern id="p2">
                <rule context="r"><assert test="f:g() = 7">expected 7, got <value-of select="f:g()"/></assert></rule>
            </pattern>
        </schema>"#
    ))
    .unwrap();
    assert!(evaluate(&s_r5, &doc).unwrap().is_empty());

    // R6a: pattern `<let>` calling f:g() after an earlier `<let>` in the same pattern.
    let s_r6a = parse(&format!(
        r#"<schema xmlns="http://purl.oclc.org/dsdl/schematron" queryBinding="xslt2">
            {fn_decl}
            <pattern id="p1">
                <let name="v" value="7"/>
                <let name="w" value="f:g()"/>
                <rule context="r"><assert test="$w = 7">expected 7, got <value-of select="$w"/></assert></rule>
            </pattern>
        </schema>"#
    ))
    .unwrap();
    assert!(evaluate(&s_r6a, &doc).unwrap().is_empty());

    // R6b: phase `<let>` calling f:g() referencing schema-wide v=3 (and shadowed phase v=4).
    let s_r6b = parse(&format!(
        r#"<schema xmlns="http://purl.oclc.org/dsdl/schematron" queryBinding="xslt2" defaultPhase="ph">
            {fn_decl}
            <let name="v" value="3"/>
            <phase id="ph">
                <let name="from_schema" value="f:g()"/>
                <let name="v" value="4"/>
                <let name="from_phase" value="f:g()"/>
                <active pattern="p1"/>
            </phase>
            <pattern id="p1">
                <rule context="r">
                    <assert test="$from_schema = 3 and $from_phase = 4">got <value-of select="$from_schema"/>/<value-of select="$from_phase"/></assert>
                </rule>
            </pattern>
        </schema>"#
    ))
    .unwrap();
    assert!(evaluate(&s_r6b, &doc).unwrap().is_empty());

    // R6c: pattern shadowing (p1 has v=1, p2 has v=2 and w=f:g()) must yield 2, never stale 1.
    let s_r6c = parse(&format!(
        r#"<schema xmlns="http://purl.oclc.org/dsdl/schematron" queryBinding="xslt2">
            {fn_decl}
            <pattern id="p1">
                <let name="v" value="1"/>
                <rule context="r"><assert test="f:g() = 1">p1 got <value-of select="f:g()"/></assert></rule>
            </pattern>
            <pattern id="p2">
                <let name="v" value="2"/>
                <let name="w" value="f:g()"/>
                <rule context="r"><assert test="$w = 2 and f:g() = 2">p2 got <value-of select="$w"/>/<value-of select="f:g()"/></assert></rule>
            </pattern>
        </schema>"#
    ))
    .unwrap();
    assert!(evaluate(&s_r6c, &doc).unwrap().is_empty());

    // R6d: schema-wide `<let>` calling f:g() reading an earlier schema-wide `<let>`.
    let s_r6d = parse(&format!(
        r#"<schema xmlns="http://purl.oclc.org/dsdl/schematron" queryBinding="xslt2">
            {fn_decl}
            <let name="v" value="5"/>
            <let name="w" value="f:g()"/>
            <pattern id="p1">
                <rule context="r"><assert test="$w = 5">expected 5, got <value-of select="$w"/></assert></rule>
            </pattern>
        </schema>"#
    ))
    .unwrap();
    assert!(evaluate(&s_r6d, &doc).unwrap().is_empty());
}

// Regression R7: absolute contexts with top-level whitespace stay linear on 4000 nodes.
#[test]
fn absolute_context_with_whitespace_is_linear_on_4000_nodes() {
    let xml = format!("<r>{}</r>", "<a/>".repeat(4000));
    let doc = RoxmlDoc::parse(&xml);

    for ctx in ["/r/a [true()]", "/r / a"] {
        let s = parse(&format!(
            r#"<schema xmlns="http://purl.oclc.org/dsdl/schematron" queryBinding="xslt2">
                <pattern>
                    <rule context="{ctx}">
                        <assert test="true()">ok</assert>
                    </rule>
                </pattern>
            </schema>"#
        ))
        .unwrap();
        let start = std::time::Instant::now();
        let trace = schematron_engine::evaluate_trace(&s, &doc).unwrap();
        let elapsed = start.elapsed();
        let fired = trace
            .iter()
            .filter(|e| matches!(e, schematron_engine::Event::FiredRule { .. }))
            .count();
        assert_eq!(fired, 4000, "{ctx}");
        // Quadratic behavior took > 1s in release and > 15s in debug; linear finishes in ms.
        assert!(
            elapsed < std::time::Duration::from_secs(2),
            "{ctx} took {elapsed:?} on 4000 nodes"
        );
    }
}

// Regression R10a: top-level `|` inside `if`/`for` must not be split out as a separate branch.
#[test]
fn context_if_else_union_does_not_split_else_branch() {
    let doc = RoxmlDoc::parse("<r><a/><b/><c/></r>");
    let s = parse(
        r#"<schema xmlns="http://purl.oclc.org/dsdl/schematron" queryBinding="xslt2">
            <pattern>
                <rule context="if (true()) then a else b | c">
                    <report test="true()"><name/></report>
                </rule>
            </pattern>
        </schema>"#,
    )
    .unwrap();
    let reports = evaluate(&s, &doc).unwrap();
    let names: Vec<_> = reports.iter().map(|r| r.message.as_str()).collect();
    assert_eq!(names, ["a"]);
}
