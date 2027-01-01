// Scorer: turns the raw tool output in $OUT_DIR into xtask/gds-compare/results.json.
//
//   node src/score.mjs [--out <file>]        (default: xtask/gds-compare/results.json)
//
// Method (same as xtask/gds for BarrierLab, and as the original UK GDS audit):
//
// 1. Explicit mapping. Each of the 142 GDS barriers ("Category::Name") is
//    credited to a tool only if one of the rule IDs listed for that barrier in
//    the tool's *_MAP below fired on the barrier's fixture page. Barriers not
//    listed have no rule of that tool that directly tests them. Nothing else
//    counts: a finding of an unmapped rule (wrapper template, incidental
//    markup of the example, or a different barrier on a shared
//    example-pages/*.html file) never credits a barrier.
//
// 2. Classification per barrier and tool:
//      fail    at least one mapped rule reported a definite failure
//              (axe violation, HTMLCS error, IBM violation, Alfa failed,
//              auditmysite finding)
//      review  no mapped failure, but at least one mapped rule asked for
//              review (axe incomplete, HTMLCS warning, IBM potentialviolation
//              or manual, Alfa cantTell, auditmysite assessment of a kind
//              other than the generic `manual_review` checklist reminders)
//      none    otherwise (also when the page could not be scanned; such
//              page errors are counted in results.json)
//
// 3. Baseline-wrapper noise filter. All tests/*.html fixtures share the GDS
//    wrapper template. Every tool also scans __baseline__.html, the same
//    wrapper with a harmless paragraph and no barrier (lib.mjs). If a mapped
//    rule fires on that baseline page, it would fire on every wrapper fixture
//    whether or not the barrier is present, so for tests/*.html fixtures it
//    is NOT credited, unless an entry in BASELINE_OVERRIDES below documents
//    why the fixture's own markup triggers it. Standalone example-pages/*.html
//    fixtures do not use the wrapper and are not filtered. results.json lists
//    each tool's baseline rules, every override that was applied, and the
//    counts without overrides.

import fs from 'node:fs';
import path from 'node:path';
import { BASELINE_REL, OUT_DIR, PKG_DIR, REPO_ROOT, gdsCommit, loadFixtures } from './lib.mjs';

// ============================================================================
// Per-barrier rule mappings
// ============================================================================

// axe-core rule IDs (https://dequeuniversity.com/rules/axe/4.14).
const AXE_MAP = {
  'Page Layout::Wide page forces users to scroll horizontally': ['scrollable-region-focusable'],
  'Colour and Contrast::Small text does not have a contrast ratio of at least 4.5:1 so does not meet AA': ['color-contrast'],
  'Colour and Contrast::Large text does not have a contrast ratio of at least 3:1 so does not meet AA': ['color-contrast'],
  'Colour and Contrast::Small text does not have a contrast ratio of at least 7:1 so does not meet AAA': ['color-contrast', 'color-contrast-enhanced'],
  'Colour and Contrast::Large text does not have a contrast ratio of at least 4.5:1 so does not meet AAA': ['color-contrast', 'color-contrast-enhanced'],
  'Typography::Blink element found': ['blink'],
  'Typography::Marquee element found': ['marquee'],
  'Language of content::html element has an empty lang attribute': ['html-has-lang', 'html-lang-valid'],
  'Language of content::html element has an invalid value in the lang attribute': ['html-lang-valid'],
  'Language of content::lang attribute used to identify change of language, but with invalid value': ['valid-lang'],
  'Language of content::html element is missing a lang attribute': ['html-has-lang'],
  'Page Title::Empty page title': ['document-title'],
  'Page Title::Missing page title': ['document-title'],
  'Headings::Empty heading': ['empty-heading'],
  'Headings::Missing H1': ['page-has-heading-one'],
  'Headings::Headings not structured in a hierarchical manner': ['heading-order'],
  'Lists::LI element with no parent': ['listitem'],
  'Lists::DT or DD elements that are not contained within a DL element': ['dlitem'],
  'Lists::Improperly nested lists': ['list'],
  'Tables::Table that only has TH elements in it': ['th-has-data-cells'],
  'Tables::Table has an empty table header': ['empty-table-header'],
  'Images::Image with presentation role has non-empty alt': ['aria-allowed-role', 'presentation-role-conflict'],
  'Images::Image with no alt attribute': ['image-alt'],
  'Multimedia::Embedded video file is missing text alternative': ['video-caption'],
  'Links::Image link with no alternative text': ['link-name', 'image-alt'],
  'Links::Blank link text': ['link-name'],
  'Links::Links with the same text go to different pages': ['identical-links-same-purpose'],
  'Links::Image link alt text repeats text in the link': ['image-redundant-alt'],
  'Buttons::Image button has no alt attribute': ['input-image-alt'],
  'Buttons::Empty button': ['button-name'],
  'Buttons::Empty alt attribute on image button': ['input-image-alt'],
  'Forms::Labels missing when they would look clumsy for some form controls': ['label'],
  'Forms::Form element has no label': ['label'],
  'Forms::Label element with for= attribute but not matching id= attribute of form control': ['label'],
  'Forms::Empty label found': ['label'],
  'Forms::Two unique labels, but identical for= attributes': ['form-field-multiple-labels'],
  'Forms::Errors identified with a poor colour contrast': ['color-contrast'],
  'Forms::Missing labels in checkboxes': ['label'],
  'Navigation::Inadequately-sized clickable targets found': ['target-size'],
  'Keyboard Access::Tabindex greater than 0': ['tabindex'],
  'Frames::iframe is missing a title attribute': ['frame-title'],
  'HTML::Invalid ARIA role names': ['aria-roles'],
};

// HTML_CodeSniffer codes as reported by Pa11y, with the
// "WCAG2AA.Principle<n>.Guideline<n>_<n>." prefix removed (see pa11yCode()).
const PA11Y_MAP = {
  'Typography::Blink element found': ['2_2_2.F47'],
  'Language of content::html element has an empty lang attribute': ['3_1_1.H57.3.Lang', '3_1_1.H57.2'],
  'Language of content::html element is missing a lang attribute': ['3_1_1.H57.2'],
  'Page Title::Empty page title': ['2_4_2.H25.1.EmptyTitle'],
  'Page Title::Missing page title': ['2_4_2.H25.1.NoTitleEl'],
  'Headings::Empty heading': ['1_3_1.H42.2'],
  // G141 "This h2 element appears to be the primary document heading, so should be an h1 element."
  'Headings::Missing H1': ['1_3_1_A.G141'],
  'Headings::Headings not structured in a hierarchical manner': ['1_3_1_A.G141'],
  'Tables::Table with column headers and double row headers': ['1_3_1.H43.HeadersRequired'],
  'Tables::Table has no scope attributes': ['1_3_1.H43,H63'],
  'Tables::Table has no table headings': ['1_3_1.H39.3.LayoutTable'],
  'Tables::Table with inconsistent numbers of columns in rows': ['1_3_1.H43.MissingHeaderIds'],
  'Tables::Table is missing a caption': ['1_3_1.H39.3.NoCaption'],
  'Tables::Table has an empty table header': ['1_3_1.H63.1'],
  'Images::Image with no alt attribute': ['1_1_1.H37'],
  'Images::Image has empty alt and non-empty title': ['1_1_1.H67.1'],
  'Images::Image that conveys information has an empty alt attribute': ['1_1_1.H67.2'],
  'Links::Image link with no alternative text': ['1_1_1.H30.2'],
  'Links::Blank link text': ['4_1_2.H91.A.NoContent'],
  'Buttons::Image button has no alt attribute': ['1_1_1.H36', '4_1_2.H91.InputImage.Name'],
  'Buttons::Empty button': ['4_1_2.H91.Button.Name'],
  'Buttons::Empty alt attribute on image button': ['1_1_1.H36', '4_1_2.H91.InputImage.Name'],
  'Forms::Labels missing when they would look clumsy for some form controls': ['4_1_2.H91.InputText.Name', '1_3_1.F68'],
  'Forms::Group of radio buttons not enclosed in a fieldset': ['1_3_1.H71.SameName'],
  'Forms::Form element has no label': ['4_1_2.H91.InputText.Name', '1_3_1.F68'],
  'Forms::Fieldset without a legend': ['4_1_2.H91.Fieldset.Name', '1_3_1.H71.NoLegend'],
  'Forms::Empty legend': ['4_1_2.H91.Fieldset.Name'],
  'Forms::Label element with for= attribute but not matching id= attribute of form control': ['4_1_2.H91.InputCheckbox.Name', '1_3_1.F68'],
  'Forms::Group of check boxes not enclosed in a fieldset': ['1_3_1.H71.SameName'],
  'Forms::Errors identified with a poor colour contrast': ['1_4_3.G18.Fail'],
  'Forms::Missing labels in checkboxes': ['4_1_2.H91.InputCheckbox.Name', '1_3_1.F68'],
  'Forms::Placeholder no label': ['4_1_2.H91.InputSearch.Name', '1_3_1.F68'],
  'Forms::Form control that changes context without warning': ['3_2_2.H32.2'],
  'Frames::iframe is missing a title attribute': ['2_4_1.H64.1'],
  'HTML::Duplicate id': ['4_1_1.F77'],
  'HTML::Deprecated center element': ['1_3_1.H49.Center'],
  'HTML::Inline style adds colour': ['1_4_3_F24.F24.FGColour'],
  'HTML::Deprecated font element': ['1_3_1.H49.Font'],
};

// IBM Equal Access rule IDs (https://able.ibm.com/rules/). Not mapped on
// purpose: aria_content_in_landmark and style_color_misuse (fire on the
// baseline wrapper); form_submit_button_exists and text_sensory_misuse only
// where the barrier is exactly that.
const IBM_MAP = {
  'Content::Content identified by location': ['text_sensory_misuse'],
  'Colour and Contrast::Small text does not have a contrast ratio of at least 4.5:1 so does not meet AA': ['text_contrast_sufficient'],
  'Colour and Contrast::Large text does not have a contrast ratio of at least 3:1 so does not meet AA': ['text_contrast_sufficient'],
  'Colour and Contrast::Small text does not have a contrast ratio of at least 7:1 so does not meet AAA': ['text_contrast_sufficient'],
  'Colour and Contrast::Large text does not have a contrast ratio of at least 4.5:1 so does not meet AAA': ['text_contrast_sufficient'],
  'Typography::Blink element found': ['blink_elem_deprecated'],
  'Typography::Marquee element found': ['marquee_elem_avoid'],
  'Language of content::html element has an empty lang attribute': ['html_lang_valid', 'html_lang_exists'],
  'Language of content::html element has an invalid value in the lang attribute': ['html_lang_valid'],
  'Language of content::lang attribute used to identify change of language, but with invalid value': ['element_lang_valid'],
  'Language of content::html element is missing a lang attribute': ['html_lang_exists'],
  'Page Title::Empty page title': ['page_title_exists'],
  'Page Title::Missing page title': ['page_title_exists'],
  'Headings::Text formatting used instead of an actual heading': ['text_block_heading'],
  'Lists::List not marked up as a list': ['list_markup_review'],
  'Tables::Table with column headers and double row headers': ['table_headers_related'],
  'Tables::Table has no scope attributes': ['table_headers_related'],
  'Tables::Table has no table headings': ['table_headers_exists'],
  'Tables::Table with inconsistent numbers of columns in rows': ['table_headers_related'],
  'Images::Image with presentation role has non-empty alt': ['img_alt_decorative', 'aria_role_valid'],
  'Images::Image with no alt attribute': ['img_alt_valid'],
  'Images::Image has empty alt and non-empty title': ['img_alt_null'],
  'Images::Image alt attribute contains image file name': ['img_alt_misuse'],
  'Multimedia::Embedded video file is missing text alternative': ['caption_track_exists'],
  'Links::Image link with no alternative text': ['a_text_purpose'],
  'Links::Blank link text': ['a_text_purpose'],
  'Links::Image link alt text repeats text in the link': ['img_alt_redundant'],
  'Buttons::Image button has no alt attribute': ['imagebutton_alt_exists'],
  'Buttons::Empty button': ['input_label_exists'],
  'Buttons::Empty alt attribute on image button': ['imagebutton_alt_exists'],
  'Forms::Labels missing when they would look clumsy for some form controls': ['input_label_exists'],
  'Forms::Group of radio buttons not enclosed in a fieldset': ['input_checkboxes_grouped'],
  'Forms::Form element has no label': ['input_label_exists'],
  'Forms::Label element with for= attribute but not matching id= attribute of form control': ['input_label_exists'],
  'Forms::Group of check boxes not enclosed in a fieldset': ['input_checkboxes_grouped'],
  'Forms::Empty label found': ['label_content_exists', 'input_label_exists'],
  'Forms::Two unique labels, but identical for= attributes': ['form_label_unique'],
  'Forms::Errors identified with a poor colour contrast': ['text_contrast_sufficient'],
  'Forms::Missing labels in checkboxes': ['input_label_exists'],
  'Forms::Placeholder no label': ['input_label_visible'],
  'Forms::Form control that changes context without warning': ['form_submit_button_exists'],
  'Keyboard Access::Keyboard focus assigned to a non focusable element using tabindex=0': ['element_tabbable_role_valid'],
  'Frames::iframe is missing a title attribute': ['frame_title_exists'],
  'HTML::Duplicate id': ['element_id_unique'],
  'HTML::Invalid ARIA role names': ['aria_role_allowed'],
};

// Siteimprove Alfa rule IDs (https://alfa.siteimprove.com/rules). Not mapped
// on purpose: sia-r57 and sia-r87 (fire on the baseline wrapper) and sia-r78
// (reacts to the wrapper h1).
const ALFA_MAP = {
  'Colour and Contrast::Small text does not have a contrast ratio of at least 4.5:1 so does not meet AA': ['sia-r69', 'sia-r66'],
  'Colour and Contrast::Large text does not have a contrast ratio of at least 3:1 so does not meet AA': ['sia-r69', 'sia-r66'],
  'Colour and Contrast::Small text does not have a contrast ratio of at least 7:1 so does not meet AAA': ['sia-r66', 'sia-r69'],
  'Colour and Contrast::Large text does not have a contrast ratio of at least 4.5:1 so does not meet AAA': ['sia-r66', 'sia-r69'],
  'Typography::Inadequate line height used': ['sia-r73'],
  'Typography::All caps text found': ['sia-r72'],
  'Typography::Blink element found': ['sia-r70'],
  'Typography::Italics used on long sections of text': ['sia-r85'],
  'Typography::Marquee element found': ['sia-r70'],
  'Typography::Very small text found': ['sia-r74', 'sia-r75'],
  'Typography::Justified text found': ['sia-r71'],
  'Language of content::html element has an empty lang attribute': ['sia-r4'],
  'Language of content::html element has an invalid value in the lang attribute': ['sia-r5'],
  'Language of content::lang attribute used to identify change of language, but with invalid value': ['sia-r7'],
  'Language of content::html element is missing a lang attribute': ['sia-r4'],
  'Page Title::Empty page title': ['sia-r1'],
  'Page Title::Missing page title': ['sia-r1'],
  'Headings::Empty heading': ['sia-r64'],
  'Headings::Missing H1': ['sia-r61'],
  'Headings::Headings not structured in a hierarchical manner': ['sia-r53'],
  'Lists::Improperly nested lists': ['sia-r68'],
  'Tables::Table with inconsistent numbers of columns in rows': ['sia-r76'],
  'Tables::Table that only has TH elements in it': ['sia-r46'],
  'Images::Image with no alt attribute': ['sia-r2'],
  'Images::Image has empty alt and non-empty title': ['sia-r67', 'sia-r86'],
  'Images::Image alt attribute contains image file name': ['sia-r39'],
  'Links::Image link with no alternative text': ['sia-r11'],
  'Links::Blank link text': ['sia-r11'],
  'Links::Links with the same text go to different pages': ['sia-r41', 'sia-r81'],
  'Buttons::Image button has no alt attribute': ['sia-r28'],
  'Buttons::Empty button': ['sia-r12'],
  'Buttons::Empty alt attribute on image button': ['sia-r28'],
  'Forms::Labels missing when they would look clumsy for some form controls': ['sia-r8'],
  'Forms::Form element has no label': ['sia-r8'],
  'Forms::Label element with for= attribute but not matching id= attribute of form control': ['sia-r8'],
  'Forms::Empty label found': ['sia-r8'],
  'Forms::Errors identified with a poor colour contrast': ['sia-r69', 'sia-r66'],
  'Forms::Missing labels in checkboxes': ['sia-r8'],
  'Navigation::Inadequately-sized clickable targets found': ['sia-r113', 'sia-r111'],
  'Keyboard Access::Keyboard focus is not indicated visually': ['sia-r65'],
  'Frames::iframe is missing a title attribute': ['sia-r13'],
  'CSS::Content is not readable and functional when text is increased': ['sia-r80'],
  'HTML::Deprecated center element': ['sia-r70'],
  'HTML::Invalid ARIA role names': ['sia-r21', 'sia-r110'],
  'HTML::PRE element without CODE element inside it': ['sia-r79'],
  'HTML::Deprecated font element': ['sia-r70'],
};

// auditmysite (BarrierLab rules in live Chrome): mirrors MAPPING in
// xtask/gds/src/main.rs plus the a11y_journey.* browser rules with which
// auditmysite reports the same barrier.
const AMS_MAP = {
  'Buttons::Empty alt attribute on image button': ['images/input-alt-missing', 'buttons/name-missing'],
  'Buttons::Empty button': ['buttons/name-missing'],
  'Buttons::Image button has no alt attribute': ['images/input-alt-missing', 'buttons/name-missing'],
  'Buttons::Uninformative alt attribute value on image button': ['images/alt-suspicious', 'buttons/generic-name'],
  'CSS::Content is not readable and functional when text is increased': ['text-spacing/clipped', 'text/overflow-clipped'],
  'CSS::Non-decorative content inserted using CSS': ['css/generated-content'],
  "CSS::Page zoom - boxes that don't expand with the text": ['text-spacing/clipped', 'text/overflow-clipped'],
  'Colour and Contrast::Focus not visible': ['focus/indicator-missing', 'focus/outline-removed', 'a11y_journey.focus_indicator_not_detected'],
  'Colour and Contrast::Small text does not have a contrast ratio of at least 4.5:1 so does not meet AA': ['contrast/text-insufficient'],
  'Colour and Contrast::Large text does not have a contrast ratio of at least 3:1 so does not meet AA': ['contrast/text-insufficient'],
  'Colour and Contrast::Small text does not have a contrast ratio of at least 7:1 so does not meet AAA': ['contrast/text-enhanced', 'contrast/text-insufficient'],
  'Colour and Contrast::Large text does not have a contrast ratio of at least 4.5:1 so does not meet AAA': ['contrast/text-enhanced', 'contrast/text-insufficient'],
  'Content::Content is not in correct reading order in source code': ['order/visual-mismatch'],
  'Content::Content is not organised into well-defined groups or chunks, using headings, lists, and other visual mechanisms': ['headings/none'],
  'Content::First instance of abbreviation not expanded': ['language/abbreviation-unexpanded'],
  'Forms::Empty label found': ['names/required-missing', 'forms/label-missing'],
  'Forms::Empty legend': ['forms/group-name-missing'],
  'Forms::Error messages - no suggestion for corrections given, e.g. required format': ['forms/instructions-missing'],
  'Forms::Errors are not identified': ['forms/error-unidentified'],
  'Forms::Errors identified with a poor colour contrast': ['contrast/text-insufficient'],
  'Forms::Fieldset without a legend': ['forms/group-name-missing'],
  'Forms::Form control that changes context without warning': ['context/on-input', 'forms/no-submit'],
  'Forms::Form element has no label': ['forms/label-missing', 'names/required-missing'],
  'Forms::Group of check boxes not enclosed in a fieldset': ['forms/group-missing'],
  'Forms::Group of radio buttons not enclosed in a fieldset': ['forms/group-missing'],
  'Forms::Label element with for= attribute but not matching id= attribute of form control': ['forms/label-missing', 'names/required-missing'],
  'Forms::Labels missing when they would look clumsy for some form controls': ['forms/label-missing', 'names/required-missing'],
  'Forms::Missing labels in checkboxes': ['forms/label-missing', 'names/required-missing'],
  'Forms::Non-unique field label found': ['forms/duplicate-label'],
  'Forms::Placeholder no label': ['forms/placeholder-as-label', 'forms/label-missing'],
  'Forms::Two unique labels, but identical for= attributes': ['forms/label-multiple'],
  'Frames::iframe is missing a title attribute': ['frames/name-missing'],
  'HTML::Duplicate id': ['ids/duplicate'],
  'HTML::Invalid ARIA role names': ['aria/role-invalid'],
  'Headings::Empty heading': ['headings/empty'],
  'Headings::Headings not structured in a hierarchical manner': ['headings/skip-level', 'a11y_journey.heading_level_skip'],
  'Headings::Missing H1': ['headings/h1-missing', 'a11y_journey.heading_missing_h1'],
  'Headings::Text formatting used instead of an actual heading': ['headings/visual-only'],
  'Images::Background image that conveys information does not have a text alternative': ['images/css-image-text-alternative'],
  'Images::Image alt attribute contains image file name': ['images/alt-suspicious'],
  'Images::Image has alt and title that are different': ['images/alt-title-mismatch'],
  'Images::Image has empty alt and non-empty title': ['images/alt-empty-with-title'],
  'Images::Image with no alt attribute': ['images/alt-missing'],
  'Images::Image with presentation role has non-empty alt': ['images/presentation-with-alt'],
  'Keyboard Access::Accesskey attribute used': ['keyboard/accesskey-used'],
  "Keyboard Access::Concertina items don't get keyboard focus": ['keyboard/pointer-only', 'keyboard/click-handler-not-focusable'],
  'Keyboard Access::Fake button is not keyboard accessible': ['keyboard/pointer-only', 'keyboard/click-handler-not-focusable'],
  'Keyboard Access::Focus order in wrong order': ['order/visual-mismatch'],
  'Keyboard Access::Keyboard focus assigned to a non focusable element using tabindex=0': ['keyboard/focusable-no-role'],
  'Keyboard Access::Keyboard focus is not indicated visually': ['focus/indicator-missing', 'focus/outline-removed', 'a11y_journey.focus_indicator_not_detected'],
  'Keyboard Access::Link with a role=button does not work with space bar': ['links/role-button'],
  'Keyboard Access::Tabindex greater than 0': ['keyboard/positive-tabindex'],
  'Language of content::Text language changed without required change in direction': ['language/direction-mismatch'],
  'Language of content::Text language is in the wrong direction': ['language/direction-mismatch'],
  'Language of content::html element has lang attribute set to wrong language': ['document/lang-content-mismatch'],
  'Language of content::html element has an empty lang attribute': ['document/lang-missing', 'document/lang-invalid'],
  'Language of content::html element has an invalid value in the lang attribute': ['document/lang-invalid'],
  'Language of content::html element is missing a lang attribute': ['document/lang-missing'],
  'Language of content::lang attribute not used to identify change of language': ['language/part-unmarked'],
  'Language of content::lang attribute used to identify change of language, but with invalid value': ['language/part-invalid'],
  'Links::Adjacent links going to the same destination': ['links/adjacent-same-href'],
  'Links::Blank link text': ['links/name-missing'],
  'Links::Identifying links by colour alone': ['color/link-indistinct'],
  'Links::Image link alt text repeats text in the link': ['links/image-alt-duplicates-text'],
  'Links::Image link with no alternative text': ['links/name-missing', 'images/alt-missing'],
  'Links::Link contains only a full stop': ['links/single-character-name'],
  'Links::Link launches new window with no warning': ['links/new-window-unannounced'],
  'Links::Link not clearly identifiable and distinguishable from surrounding text': ['color/link-indistinct'],
  'Links::Link text does not make sense out of context': ['links/purpose-link-only', 'links/generic-name'],
  'Links::Link text with identical title': ['names/description-duplicates-name'],
  'Links::Link to #, invalid hypertext reference': ['links/invalid-href'],
  'Links::Link to PDF does not include information on file format and file size': ['links/file-format-unannounced'],
  'Links::Link to a multimedia file, no transcript': ['links/file-format-unannounced'],
  'Links::Link to an image, no text alternative': ['links/file-format-unannounced'],
  'Links::Link to javascript, invalid hypertext reference': ['links/invalid-href'],
  'Links::Links to a sound file, no transcript': ['links/file-format-unannounced'],
  'Links::Links with the same text go to different pages': ['links/ambiguous-name'],
  'Links::Non-specific link text': ['links/generic-name', 'links/purpose-link-only', 'a11y_journey.link_text_generic'],
  'Links::Uninformative link text': ['links/generic-name', 'links/purpose-link-only', 'a11y_journey.link_text_generic'],
  'Lists::DT or DD elements that are not contained within a DL element': ['lists/invalid-structure', 'lists/item-outside-list'],
  'Lists::Improperly nested lists': ['lists/invalid-structure'],
  'Lists::LI element with no parent': ['lists/item-outside-list'],
  'Lists::List not marked up as a list': ['lists/visual-only'],
  'Multimedia::Embedded audio file is missing text alternative': ['media/audio-transcript-missing'],
  'Multimedia::Embedded video file is missing text alternative': ['media/video-captions-missing'],
  'Navigation::Inadequately-sized clickable targets found': ['targets/size', 'targets/size-enhanced'],
  'Page Layout::Wide page forces users to scroll horizontally': ['reflow/min-width', 'keyboard/scrollable-region-not-focusable'],
  'Page Title::Empty page title': ['document/title-empty'],
  'Page Title::Missing page title': ['document/title-missing'],
  'Tables::Table has an empty table header': ['tables/header-empty'],
  'Tables::Table has no scope attributes': ['tables/header-without-data'],
  'Tables::Table has no table headings': ['tables/header-missing'],
  'Tables::Table is missing a caption': ['tables/name-missing'],
  'Tables::Table nested within table': ['tables/nested'],
  'Tables::Table nested within table header': ['tables/nested'],
  'Tables::Table that only has TH elements in it': ['tables/header-without-data'],
  'Tables::Table with column headers and double row headers': ['tables/complex-headers-unassociated'],
  'Typography::All caps text found': ['text/all-caps'],
  'Typography::Blink element found': ['motion/blink-element'],
  'Typography::Inadequate line height used': ['text/line-height-tight'],
  'Typography::Italics used on long sections of text': ['text/italic-long'],
  'Typography::Justified text found': ['text/justified'],
  'Typography::Marquee element found': ['motion/infinite-animation'],
  'Typography::Very small text found': ['text/small-font'],
};

// ============================================================================
// Baseline-noise overrides (see step 3 in the header)
// ============================================================================
//
// tool id -> barrier id -> { rule, reason }. Each entry re-admits one mapped
// rule that also fires on the clean baseline wrapper, because the fixture's
// own markup demonstrably triggers it. Keep this list short and justified.
const BASELINE_OVERRIDES = {
  'siteimprove-alfa': {
    'Typography::Inadequate line height used': {
      rule: 'sia-r73',
      reason:
        'sia-r73 flags the baseline paragraph because the wrapper keeps the browser default ' +
        'line-height (about 1.15 < 1.5). On this fixture it flags the example paragraph ' +
        '<p class="line-height">, which tests.css sets to line-height: 90% - the barrier ' +
        'itself. The paragraph fails either way, so the credit is not attributable to the ' +
        'barrier alone; results.json reports the count without this override as well.',
    },
  },
};

// ============================================================================
// Normalisation: raw tool output -> [{ rule, level: 'fail' | 'review' }] per page
// ============================================================================

const pa11yCode = (code) => code.replace(/^WCAG2AA\.Principle\d+\.Guideline\d+_\d+\./, '');

function axeFindings(mode) {
  return (page) => [
    ...page[mode].violations.map((x) => ({ rule: x.id, level: 'fail' })),
    ...page[mode].incomplete.map((x) => ({ rule: x.id, level: 'review' })),
  ];
}

function pa11yFindings(page) {
  const out = [];
  for (const i of page.issues) {
    if (i.type === 'error') out.push({ rule: pa11yCode(i.code), level: 'fail' });
    else if (i.type === 'warning') out.push({ rule: pa11yCode(i.code), level: 'review' });
  }
  return out;
}

function ibmFindings(page) {
  const out = [];
  for (const i of page.issues) {
    if (i.level === 'violation') out.push({ rule: i.ruleId, level: 'fail' });
    else if (i.level === 'potentialviolation' || i.level === 'manual') out.push({ rule: i.ruleId, level: 'review' });
  }
  return out;
}

function alfaFindings(page) {
  return page.issues.map((i) => ({ rule: i.ruleId, level: i.outcome === 'failed' ? 'fail' : 'review' }));
}

function amsFindings(page) {
  return [
    ...(page.findings ?? []).map((x) => ({ rule: x.rule_id, level: 'fail' })),
    // `manual_review` entries are generic checklist reminders emitted on every
    // page, not detections; they are excluded.
    ...(page.accessibility_assessments ?? [])
      .filter((a) => a.kind !== 'manual_review')
      .map((a) => ({ rule: a.rule_id, level: 'review' })),
  ];
}

// ============================================================================
// Tools
// ============================================================================

function readOptional(file) {
  const p = path.join(OUT_DIR, file);
  return fs.existsSync(p) ? JSON.parse(fs.readFileSync(p, 'utf8')) : null;
}

/** Index raw output by page path relative to the server root. */
function byPage(raw) {
  if (raw.pages) {
    // auditmysite batch report: list of pages with absolute URLs
    return Object.fromEntries(raw.pages.map((p) => [new URL(p.url).pathname.slice(1), p]));
  }
  return raw.results;
}

function toolDefinitions() {
  const axe = readOptional('raw-axe.json');
  const pa11y = readOptional('raw-pa11y.json');
  const ibm = readOptional('raw-ibm.json');
  const alfa = readOptional('raw-alfa.json');
  const amsAa = readOptional('raw-ams-aa.json');
  const amsAaa = readOptional('raw-ams-aaa.json');
  const tools = [];
  if (axe) {
    const tags = (m) => JSON.stringify(axe.modes[m]);
    tools.push(
      { id: 'axe-core-wcag22aa-bp', name: 'axe-core', version: axe.version, raw: axe, map: AXE_MAP,
        mode: `WCAG 2.2 AA + best-practice tags ${tags('wcag22aaBp')}`, findings: axeFindings('wcag22aaBp') },
      { id: 'axe-core-default', name: 'axe-core (default)', version: axe.version, raw: axe, map: AXE_MAP,
        mode: 'Default axe.run() (default-enabled rules; target-size is off by default)', findings: axeFindings('default') },
      { id: 'axe-core-wcag22aaa-bp', name: 'axe-core (WCAG 2.2 AAA + best-practice)', version: axe.version, raw: axe,
        map: AXE_MAP, mode: `WCAG 2.2 A/AA/AAA + best-practice tags ${tags('allWithAaa')}`, findings: axeFindings('allWithAaa') },
    );
  }
  if (pa11y) {
    tools.push({ id: 'pa11y-htmlcs', name: 'Pa11y (HTML_CodeSniffer)', raw: pa11y, map: PA11Y_MAP,
      version: `pa11y ${pa11y.version} / @pa11y/html_codesniffer ${pa11y.htmlcsVersion}`,
      mode: 'runner htmlcs, standard WCAG2AA, warnings included, notices excluded', findings: pa11yFindings });
  }
  if (ibm) {
    tools.push({ id: 'ibm-equal-access', name: 'IBM Equal Access (accessibility-checker)', version: ibm.version,
      raw: ibm, map: IBM_MAP, mode: `policy ${ibm.policies.join(', ')}, rule archive ${ibm.ruleArchive}`,
      findings: ibmFindings });
  }
  if (alfa) {
    tools.push({ id: 'siteimprove-alfa', name: 'Siteimprove Alfa', raw: alfa, map: ALFA_MAP,
      version: `@siteimprove/alfa-cli ${alfa.cliVersion} / @siteimprove/alfa-rules ${alfa.rulesVersion}`,
      mode: `all ${alfa.ruleCount} rules via @siteimprove/alfa-puppeteer`, findings: alfaFindings });
  }
  for (const [level, raw] of [['aa', amsAa], ['aaa', amsAaa]]) {
    if (!raw) continue;
    tools.push({ id: `auditmysite-${level}`, name: `auditmysite (BarrierLab rules in Chrome, WCAG 2.2 ${level.toUpperCase()})`,
      version: raw.tool_version, raw, map: AMS_MAP, mode: `--modules a11y -l ${level}`, findings: amsFindings });
  }
  return tools;
}

// ============================================================================
// Scoring
// ============================================================================

const uniq = (xs) => [...new Set(xs)];
const pct = (n, total) => +((n * 100) / total).toFixed(1);

function scoreTool(tool, fixtures) {
  const pages = byPage(tool.raw);
  const baselinePage = pages[BASELINE_REL];
  if (!baselinePage || baselinePage.error) throw new Error(`${tool.id}: baseline page missing or failed`);
  const baselineRules = uniq(tool.findings(baselinePage).map((f) => f.rule)).sort();
  const overrides = BASELINE_OVERRIDES[tool.id] ?? {};

  const cases = {};
  const applied = [];
  let pageErrors = 0;
  let fail = 0, review = 0, failStrict = 0, reviewStrict = 0;
  for (const f of fixtures) {
    const mapped = tool.map[f.id] ?? [];
    const page = pages[f.fixture];
    if (!page || page.error) pageErrors++;
    const found = mapped.length && page && !page.error ? tool.findings(page).filter((x) => mapped.includes(x.rule)) : [];

    const usesWrapper = f.fixture.startsWith('tests/');
    const isNoise = (x) => usesWrapper && baselineRules.includes(x.rule);
    const allowed = (x) => !isNoise(x) || overrides[f.id]?.rule === x.rule;

    const classify = (keep) => {
      const kept = found.filter(keep);
      const fails = uniq(kept.filter((x) => x.level === 'fail').map((x) => x.rule));
      const reviews = uniq(kept.filter((x) => x.level === 'review').map((x) => x.rule));
      if (fails.length) return { status: 'fail', rules: fails };
      if (reviews.length) return { status: 'review', rules: reviews };
      return { status: 'none', rules: [] };
    };
    const result = classify(allowed);
    const strict = classify((x) => !isNoise(x));
    if (result.status !== strict.status) applied.push({ case: f.id, ...overrides[f.id] });

    cases[f.id] = result;
    if (result.status === 'fail') fail++;
    if (result.status === 'review') review++;
    if (strict.status === 'fail') failStrict++;
    if (strict.status === 'review') reviewStrict++;
  }
  const total = fixtures.length;
  return {
    summary: {
      id: tool.id, name: tool.name, version: tool.version, mode: tool.mode,
      fail, review, total: fail + review, failPct: pct(fail, total), totalPct: pct(fail + review, total),
      pageErrors, baselineRules, baselineOverridesApplied: applied,
      withoutBaselineOverrides: { fail: failStrict, review: reviewStrict },
    },
    cases,
  };
}

function barrierlabStatic(fixtures) {
  const p = path.join(REPO_ROOT, 'xtask', 'gds', 'results.json');
  const r = JSON.parse(fs.readFileSync(p, 'utf8'));
  const cases = {};
  for (const c of r.cases) {
    // not_run (static analysis lacks layout) is not a detection.
    const status = c.status === 'fail' || c.status === 'review' ? c.status : 'none';
    cases[`${c.category}::${c.name}`] = { status, rules: c.matchedRules };
  }
  const total = fixtures.length;
  const { fail, review } = r.counts;
  return {
    summary: {
      id: 'barrierlab-a11y-static', name: 'BarrierLab a11y-static (static HTML + CSS, no browser)',
      version: `a11y-static ${r.a11yStaticVersion} / a11y-rules ${r.a11yRulesVersion}`,
      mode: 'xtask/gds (copied from xtask/gds/results.json)',
      fail, review, total: fail + review, failPct: pct(fail, total), totalPct: pct(fail + review, total),
    },
    cases,
  };
}

// ============================================================================
// Main
// ============================================================================

const outIdx = process.argv.indexOf('--out');
const outPath = outIdx > 0 ? path.resolve(process.argv[outIdx + 1]) : path.join(PKG_DIR, 'results.json');

const fixtures = loadFixtures();
if (fixtures.length !== 142) throw new Error(`expected 142 GDS barriers, got ${fixtures.length}`);

const tools = toolDefinitions();
if (!tools.length) {
  console.error(`no raw output in ${OUT_DIR}; run the runners first`);
  process.exit(2);
}
const scored = [barrierlabStatic(fixtures), ...tools.map((t) => scoreTool(t, fixtures))];

const runDates = uniq(tools.map((t) => t.raw.runAt ?? t.raw.metadata?.timestamp).filter(Boolean).map((d) => d.slice(0, 10)));
const browsers = uniq(
  tools
    .map((t) => t.raw.browser ?? t.raw.execution_environment?.browser_version)
    .filter(Boolean)
    .map((b) => `Chrome ${b.replace(/^(Headless)?Chrome\//, '')} (headless)`),
);
const commit = gdsCommit();

const perCategory = {};
for (const f of fixtures) {
  perCategory[f.category] ??= { total: 0, tools: {} };
  perCategory[f.category].total++;
  for (const s of scored) {
    const c = (perCategory[f.category].tools[s.summary.id] ??= { fail: 0, review: 0 });
    const st = s.cases[f.id].status;
    if (st === 'fail') c.fail++;
    if (st === 'review') c.review++;
  }
}

const report = {
  benchmark: 'UK GDS Accessibility Tool Audit (alphagov/accessibility-tool-audit)',
  runner: 'xtask/gds-compare (self-run by the BarrierLab authors)',
  measuredOn: runDates.join(', '),
  gdsCommit: commit.sha,
  gdsCommitDate: commit.date,
  browser: browsers.join(', '),
  totalBarriers: fixtures.length,
  classification:
    'fail = a mapped rule reported a definite failure; review = no mapped failure, but a mapped rule asked for ' +
    'review; total = fail + review. Only rules listed for a barrier in src/score.mjs count. Recall only: GDS has ' +
    'no corrected counterpart pages, so false positives are not measured.',
  tools: scored.map((s) => s.summary),
  perCategory,
  cases: fixtures.map((f) => ({
    id: f.id,
    fixture: f.fixture,
    status: Object.fromEntries(scored.map((s) => [s.summary.id, s.cases[f.id].status])),
    rules: Object.fromEntries(
      scored.filter((s) => s.cases[f.id].rules.length).map((s) => [s.summary.id, s.cases[f.id].rules]),
    ),
  })),
};

fs.writeFileSync(outPath, JSON.stringify(report, null, 2) + '\n');
console.log(`wrote ${path.relative(process.cwd(), outPath) || outPath}\n`);
console.log('Tool                                                      | Fail | Rev | Tot | Fail% | Tot%  | noise-strict');
for (const t of report.tools) {
  const strict = t.withoutBaselineOverrides ? `${t.withoutBaselineOverrides.fail}+${t.withoutBaselineOverrides.review}` : '';
  console.log(
    `${t.name.slice(0, 57).padEnd(57)} | ${String(t.fail).padStart(4)} | ${String(t.review).padStart(3)} | ` +
      `${String(t.total).padStart(3)} | ${String(t.failPct).padStart(5)} | ${String(t.totalPct).padStart(5)} | ${strict}` +
      (t.pageErrors ? `  (${t.pageErrors} page errors)` : ''),
  );
}
