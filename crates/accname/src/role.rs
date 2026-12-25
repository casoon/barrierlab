//! Role computation per [HTML-AAM](https://www.w3.org/TR/html-aam-1.0/).
//!
//! The explicit `role` attribute takes precedence if it names a valid,
//! non-abstract role. Otherwise the implicit role of the HTML element applies.

use a11y_dom::{Node, ancestors};

/// Valid, non-abstract roles from WAI-ARIA 1.2.
const VALID: &[&str] = &[
    "alert",
    "alertdialog",
    "application",
    "article",
    "banner",
    "blockquote",
    "button",
    "caption",
    "cell",
    "checkbox",
    "code",
    "columnheader",
    "combobox",
    "complementary",
    "contentinfo",
    "definition",
    "deletion",
    "dialog",
    "directory",
    "document",
    "emphasis",
    "feed",
    "figure",
    "form",
    "generic",
    "grid",
    "gridcell",
    "group",
    "heading",
    "img",
    "insertion",
    "link",
    "list",
    "listbox",
    "listitem",
    "log",
    "main",
    "mark",
    "marquee",
    "math",
    "menu",
    "menubar",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "meter",
    "navigation",
    "none",
    "note",
    "option",
    "paragraph",
    "presentation",
    "progressbar",
    "radio",
    "radiogroup",
    "region",
    "row",
    "rowgroup",
    "rowheader",
    "scrollbar",
    "search",
    "searchbox",
    "separator",
    "slider",
    "spinbutton",
    "status",
    "strong",
    "subscript",
    "superscript",
    "switch",
    "tab",
    "table",
    "tablist",
    "tabpanel",
    "term",
    "textbox",
    "time",
    "timer",
    "toolbar",
    "tooltip",
    "tree",
    "treegrid",
    "treeitem",
];

/// Roles whose name is taken from their own content
/// ([ARIA: name from author *and* contents](https://w3c.github.io/aria/#namefromcontent)).
const NAME_FROM_CONTENT: &[&str] = &[
    "button",
    "cell",
    "checkbox",
    "columnheader",
    "gridcell",
    "heading",
    "link",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "option",
    "radio",
    "row",
    "rowheader",
    "sectionhead",
    "switch",
    "tab",
    "tooltip",
    "treeitem",
];

/// Roles for which ARIA **prohibits** an accessible name. Authors must not name
/// them; an `aria-label` on such an element is ignored.
const NAME_PROHIBITED: &[&str] = &[
    "caption",
    "code",
    "deletion",
    "emphasis",
    "generic",
    "insertion",
    "paragraph",
    "presentation",
    "none",
    "strong",
    "subscript",
    "superscript",
    "term",
    "time",
];

/// Whether the name of this role is computed from the element's content.
pub fn allows_name_from_content(role: &str) -> bool {
    NAME_FROM_CONTENT.contains(&role)
}

/// Whether an accessible name is prohibited for this role.
pub fn name_is_prohibited(role: &str) -> bool {
    NAME_PROHIBITED.contains(&role)
}

/// The computed role of a node.
///
/// `None` means that no role was derived. This differs from `Some("none")`,
/// which is the explicit marking as presentational.
pub fn role<'a, N: Node<'a>>(node: N) -> Option<&'static str> {
    if let Some(explicit) = node.attr("role") {
        // Multiple roles are a fallback list: the first valid one wins.
        for token in explicit.split_whitespace() {
            if let Some(known) = VALID.iter().find(|v| **v == token) {
                // WAI-ARIA 1.2, "Presentational Roles Conflict Resolution": if the
                // element is focusable or carries a global ARIA attribute,
                // `none`/`presentation` does not apply and the implicit role is used
                // instead.
                if matches!(*known, "none" | "presentation")
                    && (focusable(node) || has_global_aria(node))
                {
                    return implicit(node);
                }
                return Some(known);
            }
        }
    }
    implicit(node)
}

/// Global states and properties from WAI-ARIA 1.2 that override the
/// presentational role (§ 9.3), without `aria-hidden`, which hides the element
/// anyway. `aria-label` and `aria-labelledby` are included although they are
/// prohibited on `none`/`presentation`: for exactly that reason the browser
/// exposes the implicit role (ACT ffd0e9, `<h1 role="none" aria-label="">`
/// stays a heading).
const PRESENTATION_CONFLICT: &[&str] = &[
    "aria-atomic",
    "aria-busy",
    "aria-controls",
    "aria-current",
    "aria-describedby",
    "aria-details",
    "aria-dropeffect",
    "aria-errormessage",
    "aria-flowto",
    "aria-grabbed",
    "aria-haspopup",
    "aria-invalid",
    "aria-keyshortcuts",
    "aria-label",
    "aria-labelledby",
    "aria-live",
    "aria-owns",
    "aria-relevant",
    "aria-roledescription",
];

/// Whether the element carries a global ARIA attribute. Its presence alone
/// counts, even with an empty value: WAI-ARIA 1.2, § 9.3 asks for the
/// attribute, not for its value (ACT ffd0e9, `<h1 aria-label="" role="none">`
/// stays a heading).
fn has_global_aria<'a, N: Node<'a>>(node: N) -> bool {
    PRESENTATION_CONFLICT.iter().any(|a| node.has_attr(a))
}

/// Whether the element is focusable according to HTML, as far as the markup
/// shows: a control that is not disabled, a link with `href`, `tabindex` or
/// `contenteditable`. A disabled element is not focusable (HTML, "disabled"),
/// not even with `tabindex`.
fn focusable<'a, N: Node<'a>>(node: N) -> bool {
    let control = matches!(
        node.local_name(),
        "button" | "input" | "select" | "textarea"
    );
    if control
        && (node.has_attr("disabled")
            || ancestors(node).any(|a| a.is_element("fieldset") && a.has_attr("disabled")))
    {
        return false;
    }
    (control
        && !node
            .attr("type")
            .is_some_and(|t| t.trim().eq_ignore_ascii_case("hidden")))
        || (matches!(node.local_name(), "a" | "area") && node.has_attr("href"))
        || node
            .attr("tabindex")
            .is_some_and(|t| t.trim().parse::<i32>().is_ok())
        || node
            .attr("contenteditable")
            .is_some_and(|v| !v.trim().eq_ignore_ascii_case("false"))
}

/// The implicit role of the HTML element, regardless of `role`.
pub fn implicit<'a, N: Node<'a>>(node: N) -> Option<&'static str> {
    let tag = node.local_name();
    Some(match tag {
        "a" | "area" => {
            if node.has_attr("href") {
                "link"
            } else {
                "generic"
            }
        }
        "article" => "article",
        "aside" => "complementary",
        "blockquote" => "blockquote",
        "button" => "button",
        "caption" => "caption",
        "code" => "code",
        "datalist" => "listbox",
        "dd" => "definition",
        "del" => "deletion",
        "details" => "group",
        "dfn" => "term",
        "dialog" => "dialog",
        "dt" => "term",
        "em" => "emphasis",
        "fieldset" => "group",
        "figure" => "figure",
        "form" => "form",
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => "heading",
        "hr" => "separator",
        "html" => "document",
        "img" => match node.attr("alt") {
            // An empty alt is the explicit marking as decorative; the same conflict
            // as with `role="presentation"` overrides it.
            Some("") if !focusable(node) && !has_global_aria(node) => "presentation",
            _ => "img",
        },
        "input" => return input_role(node),
        "ins" => "insertion",
        "li" => "listitem",
        "main" => "main",
        "mark" => "mark",
        "menu" | "ul" | "ol" => "list",
        "meter" => "meter",
        "nav" => "navigation",
        "optgroup" => "group",
        "option" => "option",
        "output" => "status",
        "p" => "paragraph",
        "progress" => "progressbar",
        "search" => "search",
        "select" => {
            // Multiple selection or expanded: listbox. Otherwise combobox.
            if node.has_attr("multiple")
                || node
                    .attr("size")
                    .and_then(|s| s.trim().parse::<u32>().ok())
                    .is_some_and(|s| s > 1)
            {
                "listbox"
            } else {
                "combobox"
            }
        }
        "strong" => "strong",
        "sub" => "subscript",
        "summary" => "button",
        "sup" => "superscript",
        "table" => "table",
        "tbody" | "tfoot" | "thead" => "rowgroup",
        "td" => "cell",
        "textarea" => "textbox",
        "th" => {
            // scope decides; without scope, column header is the more frequent
            // reading and the one browsers prefer.
            match node.attr("scope") {
                Some("row") | Some("rowgroup") => "rowheader",
                _ => "columnheader",
            }
        }
        "time" => "time",
        "tr" => "row",
        // header and footer are landmarks only if they are not inside a
        // sectioning element.
        "header" => {
            if in_sectioning_content(node) {
                "generic"
            } else {
                "banner"
            }
        }
        "footer" => {
            if in_sectioning_content(node) {
                "generic"
            } else {
                "contentinfo"
            }
        }
        // section is a landmark only if it is named.
        "section" => {
            if node.has_attr("aria-label") || node.has_attr("aria-labelledby") {
                "region"
            } else {
                "generic"
            }
        }
        "div" | "span" => "generic",
        _ => return None,
    })
}

fn in_sectioning_content<'a, N: Node<'a>>(node: N) -> bool {
    ancestors(node).any(|a| matches!(a.local_name(), "article" | "aside" | "nav" | "section"))
}

fn input_role<'a, N: Node<'a>>(node: N) -> Option<&'static str> {
    let ty = node
        .attr("type")
        .map(|t| t.trim().to_ascii_lowercase())
        .unwrap_or_else(|| "text".into());
    Some(match ty.as_str() {
        "button" | "image" | "reset" | "submit" => "button",
        "checkbox" => "checkbox",
        "email" | "tel" | "text" | "url" => {
            // With a suggestions list it becomes a combobox.
            if node.has_attr("list") {
                "combobox"
            } else {
                "textbox"
            }
        }
        "number" => "spinbutton",
        "radio" => "radio",
        "range" => "slider",
        "search" => {
            if node.has_attr("list") {
                "combobox"
            } else {
                "searchbox"
            }
        }
        // password, color, date, datetime-local, file, month, time, week and
        // hidden have no role according to HTML-AAM.
        _ => return None,
    })
}
