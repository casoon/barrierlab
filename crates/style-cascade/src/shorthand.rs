//! Kurzschreibweisen in die Einzeleigenschaften zerlegen, die die Kaskade
//! auswertet. Was nicht sicher zu zerlegen ist (`var()`, Systemschriften),
//! wird zu [`Expanded::Unknown`]: die Einzeleigenschaften sind dann
//! unbestimmt, nicht geraten.

use crate::color::{parse_color, teile_oberste_ebene};
use crate::value::{font_size_px, tokens};

/// Ergebnis der Zerlegung für eine Einzeleigenschaft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Expanded {
    /// Der Wert, wie er im Stylesheet steht.
    Set(String),
    /// „Hier steht etwas, das wir nicht lesen können."
    Unknown,
    /// Eine Kurzschreibweise mit `var()`: erst am Element lässt sich die
    /// Variable einsetzen und die Kurzschreibweise zerlegen.
    Pending { shorthand: String, raw: String },
}

const KURZSCHREIBWEISEN: &[&str] = &[
    "background",
    "font",
    "border",
    "border-top",
    "border-right",
    "border-bottom",
    "border-left",
    "border-style",
    "border-width",
    "border-color",
    "outline",
    "text-decoration",
    "list-style",
    "animation",
    "flex-flow",
    "inset",
];

/// CSS Cascade 5 §7: gelten für die ganze Kurzschreibweise, also für jede
/// ihrer Einzeleigenschaften.
const CSS_WEIT: &[&str] = &["inherit", "initial", "unset", "revert", "revert-layer"];

const ZEITFUNKTIONEN: &[&str] = &[
    "linear",
    "ease",
    "ease-in",
    "ease-out",
    "ease-in-out",
    "step-start",
    "step-end",
];
const ANIMATIONS_RICHTUNGEN: &[&str] = &["normal", "reverse", "alternate", "alternate-reverse"];
const FLEX_RICHTUNGEN: &[&str] = &["row", "row-reverse", "column", "column-reverse"];
const FLEX_UMBRUCH: &[&str] = &["nowrap", "wrap", "wrap-reverse"];

fn ist_zeit(t: &str) -> bool {
    let zahl = t
        .strip_suffix("ms")
        .or_else(|| t.strip_suffix('s'))
        .unwrap_or("");
    zahl.parse::<f32>().is_ok()
}

/// Eine Schicht von `animation`: (Name, Dauer, Wiederholungen, Zustand).
/// Ein `none` gilt zuerst als `animation-fill-mode`, erst ein zweites als
/// Name — wie in CSS Animations Level 1, 3.10.
fn animations_schicht(schicht: &str) -> [String; 4] {
    let (mut name, mut dauer, mut anzahl, mut zustand) = (None, None, None, None);
    let mut fuellung = false;
    for t in tokens(schicht) {
        let l = t.to_ascii_lowercase();
        // Zeitfunktion, Richtung und Füllung braucht hier niemand.
        let unbenutzt = ZEITFUNKTIONEN.contains(&l.as_str())
            || l.starts_with("cubic-bezier(")
            || l.starts_with("steps(")
            || l.starts_with("linear(")
            || ANIMATIONS_RICHTUNGEN.contains(&l.as_str())
            || matches!(l.as_str(), "forwards" | "backwards" | "both");
        if unbenutzt {
            continue;
        }
        if ist_zeit(&l) {
            dauer.get_or_insert(l);
        } else if l == "none" && !fuellung {
            fuellung = true;
        } else if l == "infinite" || l.parse::<f32>().is_ok() {
            anzahl.get_or_insert(l);
        } else if matches!(l.as_str(), "running" | "paused") {
            zustand.get_or_insert(l);
        } else {
            name.get_or_insert_with(|| t.to_string());
        }
    }
    [
        name.unwrap_or_else(|| "none".into()),
        dauer.unwrap_or_else(|| "0s".into()),
        anzahl.unwrap_or_else(|| "1".into()),
        zustand.unwrap_or_else(|| "running".into()),
    ]
}

const RAHMEN_STILE: &[&str] = &[
    "none", "hidden", "dotted", "dashed", "solid", "double", "groove", "ridge", "inset", "outset",
];
const LINIEN: &[&str] = &["underline", "overline", "line-through", "blink", "none"];
const LISTEN_TYPEN: &[&str] = &[
    "disc",
    "circle",
    "square",
    "decimal",
    "decimal-leading-zero",
    "lower-roman",
    "upper-roman",
    "lower-alpha",
    "upper-alpha",
    "lower-latin",
    "upper-latin",
    "lower-greek",
    "disclosure-open",
    "disclosure-closed",
    "none",
];

fn alle(props: &[&str], v: &Expanded) -> Vec<(String, Expanded)> {
    props
        .iter()
        .map(|p| ((*p).to_string(), v.clone()))
        .collect()
}

fn set(v: impl Into<String>) -> Expanded {
    Expanded::Set(v.into())
}

/// Eine Rechenfunktion (CSS Values 4 §10), die eine Länge ergeben kann; in
/// einer Rahmen-Kurzschreibweise ist sie die Breite. `t` ist klein geschrieben.
fn ist_rechnung(t: &str) -> bool {
    [
        "calc(", "min(", "max(", "clamp(", "round(", "mod(", "rem(", "abs(", "hypot(",
    ]
    .iter()
    .any(|f| t.starts_with(f))
}

fn ist_farbe(t: &str) -> bool {
    t.eq_ignore_ascii_case("currentcolor") || parse_color(t, false).is_some()
}

fn ist_bild(t: &str) -> bool {
    let t = t.to_ascii_lowercase();
    t.starts_with("url(")
        || t.contains("gradient(")
        || t.starts_with("image-set(")
        || t.starts_with("image(")
        || t.starts_with("element(")
        || t.starts_with("-webkit-image-set(")
}

/// Zerlegt eine Deklaration in (Eigenschaft, Wert)-Paare. Eine Eigenschaft,
/// die keine Kurzschreibweise ist, kommt unverändert zurück.
pub(crate) fn expand(name: &str, value: &str) -> Vec<(String, Expanded)> {
    let v = value.trim();
    let hat_var = v.to_ascii_lowercase().contains("var(");
    if hat_var && KURZSCHREIBWEISEN.contains(&name) {
        return expand(name, "")
            .into_iter()
            .map(|(p, _)| {
                (
                    p,
                    Expanded::Pending {
                        shorthand: name.to_string(),
                        raw: v.to_string(),
                    },
                )
            })
            .collect();
    }
    if KURZSCHREIBWEISEN.contains(&name)
        && let Some(wort) = CSS_WEIT.iter().find(|w| v.eq_ignore_ascii_case(w))
    {
        return expand(name, "")
            .into_iter()
            .map(|(p, _)| (p, set(*wort)))
            .collect();
    }
    let mut teile = match name {
        "background" => {
            if hat_var {
                return alle(
                    &["background-color", "background-image", "background-clip"],
                    &Expanded::Unknown,
                );
            }
            let schichten = teile_oberste_ebene(v, ',');
            let bilder: Vec<&str> = schichten
                .iter()
                .map(|s| {
                    tokens(s)
                        .into_iter()
                        .find(|t| ist_bild(t))
                        .unwrap_or("none")
                })
                .collect();
            let bild = bilder.iter().any(|b| *b != "none");
            let farbe = schichten
                .last()
                .and_then(|s| tokens(s).into_iter().find(|t| ist_farbe(t)))
                .unwrap_or("transparent");
            // `text` ist als einziges Kästchenwort nur der Zuschnitt
            // (CSS Backgrounds 3 §2.9; Compositing mit `background-clip`).
            let zuschnitt = schichten
                .iter()
                .map(|s| {
                    if tokens(s).iter().any(|t| t.eq_ignore_ascii_case("text")) {
                        "text"
                    } else {
                        "border-box"
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            vec![
                ("background-clip".into(), set(zuschnitt)),
                ("background-color".into(), set(farbe)),
                (
                    "background-image".into(),
                    set(if bild {
                        bilder.join(", ")
                    } else {
                        "none".to_string()
                    }),
                ),
            ]
        }
        "font" => {
            let props = [
                "font-style",
                "font-weight",
                "font-size",
                "line-height",
                "font-family",
            ];
            if hat_var
                || matches!(
                    v,
                    "caption" | "icon" | "menu" | "message-box" | "small-caption" | "status-bar"
                )
            {
                return alle(&props, &Expanded::Unknown);
            }
            let t = tokens(v);
            let (mut stil, mut gewicht) = ("normal", "normal");
            let mut i = 0;
            while i < t.len() {
                let k = t[i].to_ascii_lowercase();
                let groesse = k.split('/').next().unwrap_or("");
                let rechnung = ["calc(", "min(", "max(", "clamp("]
                    .iter()
                    .any(|f| k.starts_with(f));
                if rechnung
                    || font_size_px(groesse, 16.0, 16.0).is_some() && !k.starts_with("normal")
                {
                    break;
                }
                match k.as_str() {
                    "italic" | "oblique" => stil = t[i],
                    "bold" | "bolder" | "lighter" => gewicht = t[i],
                    k if k.parse::<u16>().is_ok() => gewicht = t[i],
                    _ => {}
                }
                i += 1;
            }
            let Some(groesse_zeile) = t.get(i) else {
                return alle(&props, &Expanded::Unknown);
            };
            // `/` darf mit und ohne Leerraum stehen; eines in Klammern teilt nicht.
            let teile = teile_oberste_ebene(groesse_zeile, '/');
            let groesse = teile[0];
            let mut rest = t[i + 1..].iter().copied().peekable();
            let zeilenhoehe = match teile.get(1) {
                Some(&"") => rest.next(),
                Some(&l) => Some(l),
                None => match rest.next_if(|n| n.starts_with('/')) {
                    Some("/") => rest.next(),
                    Some(n) => Some(&n[1..]),
                    None => Some("normal"),
                },
            };
            let Some(zeilenhoehe) = zeilenhoehe else {
                return alle(&props, &Expanded::Unknown);
            };
            let familie = rest.collect::<Vec<_>>().join(" ");
            if familie.is_empty() {
                return alle(&props, &Expanded::Unknown);
            }
            vec![
                ("font-style".into(), set(stil)),
                ("font-weight".into(), set(gewicht)),
                ("font-size".into(), set(groesse)),
                ("line-height".into(), set(zeilenhoehe)),
                ("font-family".into(), set(familie)),
            ]
        }
        "border" | "border-top" | "border-right" | "border-bottom" | "border-left" => {
            let seiten: &[&str] = match name {
                "border" => &["top", "right", "bottom", "left"],
                "border-top" => &["top"],
                "border-right" => &["right"],
                "border-bottom" => &["bottom"],
                _ => &["left"],
            };
            let teile: Vec<(&str, Expanded)> = if hat_var {
                vec![
                    ("width", Expanded::Unknown),
                    ("style", Expanded::Unknown),
                    ("color", Expanded::Unknown),
                ]
            } else {
                let (mut breite, mut stil, mut farbe) = ("medium", "none", "currentcolor");
                for t in tokens(v) {
                    let l = t.to_ascii_lowercase();
                    if RAHMEN_STILE.contains(&l.as_str()) {
                        stil = t;
                    } else if matches!(l.as_str(), "thin" | "medium" | "thick")
                        || l.starts_with(|c: char| c.is_ascii_digit() || c == '.')
                        || ist_rechnung(&l)
                    {
                        breite = t;
                    } else {
                        farbe = t;
                    }
                }
                vec![
                    ("width", set(breite)),
                    ("style", set(stil)),
                    ("color", set(farbe)),
                ]
            };
            seiten
                .iter()
                .flat_map(|s| {
                    teile
                        .iter()
                        .map(move |(k, w)| (format!("border-{s}-{k}"), w.clone()))
                })
                .collect()
        }
        "border-style" | "border-width" | "border-color" => {
            let art = &name["border-".len()..];
            let t = if hat_var { Vec::new() } else { tokens(v) };
            let (oben, rechts, unten, links) = match t.as_slice() {
                [a] => (set(*a), set(*a), set(*a), set(*a)),
                [a, b] => (set(*a), set(*b), set(*a), set(*b)),
                [a, b, c] => (set(*a), set(*b), set(*c), set(*b)),
                [a, b, c, d] => (set(*a), set(*b), set(*c), set(*d)),
                _ => (
                    Expanded::Unknown,
                    Expanded::Unknown,
                    Expanded::Unknown,
                    Expanded::Unknown,
                ),
            };
            vec![
                (format!("border-top-{art}"), oben),
                (format!("border-right-{art}"), rechts),
                (format!("border-bottom-{art}"), unten),
                (format!("border-left-{art}"), links),
            ]
        }
        "outline" => {
            let props = ["outline-width", "outline-style", "outline-color"];
            if hat_var {
                return alle(&props, &Expanded::Unknown);
            }
            let (mut breite, mut stil, mut farbe) = ("medium", "none", "currentcolor");
            for t in tokens(v) {
                let l = t.to_ascii_lowercase();
                if l == "auto" || RAHMEN_STILE.contains(&l.as_str()) {
                    stil = t;
                } else if matches!(l.as_str(), "thin" | "medium" | "thick")
                    || l.starts_with(|c: char| c.is_ascii_digit() || c == '.')
                    || ist_rechnung(&l)
                {
                    breite = t;
                } else {
                    farbe = t;
                }
            }
            vec![
                ("outline-width".into(), set(breite)),
                ("outline-style".into(), set(stil)),
                ("outline-color".into(), set(farbe)),
            ]
        }
        "text-decoration" => {
            if hat_var {
                return alle(&["text-decoration-line"], &Expanded::Unknown);
            }
            let linien: Vec<&str> = tokens(v)
                .into_iter()
                .filter(|t| LINIEN.contains(&t.to_ascii_lowercase().as_str()))
                .collect();
            let wert = if linien.is_empty() {
                "none".to_string()
            } else {
                linien.join(" ")
            };
            vec![("text-decoration-line".into(), set(wert))]
        }
        "list-style" => {
            if hat_var {
                return alle(&["list-style-type"], &Expanded::Unknown);
            }
            let typ = tokens(v)
                .into_iter()
                .find(|t| LISTEN_TYPEN.contains(&t.to_ascii_lowercase().as_str()))
                .unwrap_or("disc");
            vec![("list-style-type".into(), set(typ))]
        }
        "animation" => {
            let props = [
                "animation-name",
                "animation-duration",
                "animation-iteration-count",
                "animation-play-state",
            ];
            if hat_var {
                return alle(&props, &Expanded::Unknown);
            }
            let schichten: Vec<[String; 4]> = teile_oberste_ebene(v, ',')
                .iter()
                .map(|s| animations_schicht(s))
                .collect();
            props
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let werte: Vec<&str> = schichten.iter().map(|s| s[i].as_str()).collect();
                    ((*p).to_string(), set(werte.join(", ")))
                })
                .collect()
        }
        "flex-flow" => {
            if hat_var {
                return alle(&["flex-direction", "flex-wrap"], &Expanded::Unknown);
            }
            let t = tokens(v);
            let finde = |liste: &[&str], vorgabe: &str| {
                t.iter()
                    .map(|t| t.to_ascii_lowercase())
                    .find(|t| liste.contains(&t.as_str()))
                    .unwrap_or_else(|| vorgabe.to_string())
            };
            vec![
                ("flex-direction".into(), set(finde(FLEX_RICHTUNGEN, "row"))),
                ("flex-wrap".into(), set(finde(FLEX_UMBRUCH, "nowrap"))),
            ]
        }
        // CSS Logical Properties 1 §4.3: ein bis vier Werte wie bei `margin`.
        "inset" => {
            let t = if hat_var { Vec::new() } else { tokens(v) };
            let werte = match t.as_slice() {
                [a] => [*a, *a, *a, *a],
                [a, b] => [*a, *b, *a, *b],
                [a, b, c] => [*a, *b, *c, *b],
                [a, b, c, d] => [*a, *b, *c, *d],
                _ => return alle(&["top", "right", "bottom", "left"], &Expanded::Unknown),
            };
            ["top", "right", "bottom", "left"]
                .into_iter()
                .zip(werte)
                .map(|(p, w)| (p.to_string(), set(w)))
                .collect()
        }
        _ => return vec![(name.to_string(), set(v))],
    };
    // `revert-layer` neben anderen Werten (`border: 1px solid revert-layer`)
    // ist ungültig und darf nicht als Schlüsselwort wirken.
    for (_, w) in &mut teile {
        if matches!(w, Expanded::Set(x) if x.eq_ignore_ascii_case("revert-layer")) {
            *w = Expanded::Unknown;
        }
    }
    teile
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(p: &[(String, Expanded)], k: &str) -> String {
        match p.iter().find(|(n, _)| n == k) {
            Some((_, Expanded::Set(v))) => v.clone(),
            Some((_, Expanded::Unknown)) => "<unknown>".into(),
            Some((_, Expanded::Pending { .. })) => "<pending>".into(),
            None => String::new(),
        }
    }

    #[test]
    fn hintergrund() {
        let p = expand("background", "#fff url(a.png) no-repeat");
        assert_eq!(get(&p, "background-color"), "#fff");
        assert_ne!(get(&p, "background-image"), "none");
        let p = expand("background", "linear-gradient(red, blue)");
        assert_eq!(get(&p, "background-color"), "transparent");
        assert_ne!(get(&p, "background-image"), "none");
        assert_eq!(get(&p, "background-clip"), "border-box");
        let p = expand("background", "linear-gradient(red, blue) text");
        assert_eq!(get(&p, "background-clip"), "text");
        let p = expand("background", "var(--bg)");
        assert_eq!(get(&p, "background-clip"), "<pending>");
        assert_eq!(get(&p, "background-color"), "<pending>");
        assert_eq!(get(&p, "background-image"), "<pending>");
    }

    #[test]
    fn schrift() {
        let p = expand("font", "italic bold 14px/1.5 Georgia, serif");
        assert_eq!(get(&p, "font-style"), "italic");
        assert_eq!(get(&p, "font-weight"), "bold");
        assert_eq!(get(&p, "font-size"), "14px");
        assert_eq!(get(&p, "line-height"), "1.5");
        assert_eq!(get(&p, "font-family"), "Georgia, serif");
        let p = expand("font", "menu");
        assert_eq!(get(&p, "font-size"), "<unknown>");
    }

    #[test]
    fn rahmen() {
        let p = expand("border", "2px solid #333");
        assert_eq!(get(&p, "border-top-width"), "2px");
        assert_eq!(get(&p, "border-bottom-style"), "solid");
        assert_eq!(get(&p, "border-top-color"), "#333");
        let p = expand("border-top", "none");
        assert_eq!(get(&p, "border-top-style"), "none");
        assert_eq!(get(&p, "border-bottom-style"), "");
        let p = expand("border-style", "solid none");
        assert_eq!(get(&p, "border-top-style"), "solid");
        assert_eq!(get(&p, "border-bottom-style"), "solid");
    }

    #[test]
    fn dekoration_und_liste() {
        assert_eq!(
            get(
                &expand("text-decoration", "underline dotted red"),
                "text-decoration-line"
            ),
            "underline"
        );
        assert_eq!(
            get(&expand("text-decoration", "none"), "text-decoration-line"),
            "none"
        );
        assert_eq!(
            get(&expand("list-style", "none"), "list-style-type"),
            "none"
        );
        assert_eq!(
            get(&expand("list-style", "square inside"), "list-style-type"),
            "square"
        );
    }

    #[test]
    fn animation() {
        let p = expand("animation", "tb-ticker 16s linear infinite");
        assert_eq!(get(&p, "animation-name"), "tb-ticker");
        assert_eq!(get(&p, "animation-duration"), "16s");
        assert_eq!(get(&p, "animation-iteration-count"), "infinite");
        assert_eq!(get(&p, "animation-play-state"), "running");
        let p = expand(
            "animation",
            "fade .3s ease-out 1s both, spin 2s infinite paused",
        );
        assert_eq!(get(&p, "animation-name"), "fade, spin");
        assert_eq!(get(&p, "animation-duration"), ".3s, 2s");
        assert_eq!(get(&p, "animation-iteration-count"), "1, infinite");
        assert_eq!(get(&p, "animation-play-state"), "running, paused");
        let p = expand("animation", "none");
        assert_eq!(get(&p, "animation-name"), "none");
        let p = expand("animation", "none none 1s");
        assert_eq!(get(&p, "animation-name"), "none");
        let p = expand("animation", "var(--a)");
        assert_eq!(get(&p, "animation-iteration-count"), "<pending>");
    }

    #[test]
    fn outline() {
        let p = expand("outline", "none");
        assert_eq!(get(&p, "outline-style"), "none");
        let p = expand("outline", "2px solid #c00");
        assert_eq!(get(&p, "outline-width"), "2px");
        assert_eq!(get(&p, "outline-style"), "solid");
        assert_eq!(get(&p, "outline-color"), "#c00");
        let p = expand("outline", "0");
        assert_eq!(get(&p, "outline-width"), "0");
        assert_eq!(get(&p, "outline-style"), "none");
        let p = expand("outline", "var(--o)");
        assert_eq!(get(&p, "outline-style"), "<pending>");
    }

    #[test]
    fn flex_flow() {
        let p = expand("flex-flow", "row-reverse wrap");
        assert_eq!(get(&p, "flex-direction"), "row-reverse");
        assert_eq!(get(&p, "flex-wrap"), "wrap");
        let p = expand("flex-flow", "wrap");
        assert_eq!(get(&p, "flex-direction"), "row");
    }

    #[test]
    fn inset() {
        let p = expand("inset", "0");
        assert_eq!(get(&p, "top"), "0");
        assert_eq!(get(&p, "left"), "0");
        let p = expand("inset", "1px 2px 3px");
        assert_eq!(get(&p, "right"), "2px");
        assert_eq!(get(&p, "bottom"), "3px");
        assert_eq!(get(&p, "left"), "2px");
        let p = expand("inset", "calc(var(--spacing) * 0)");
        assert_eq!(get(&p, "top"), "<pending>");
    }

    #[test]
    fn einzeleigenschaft_bleibt() {
        assert_eq!(
            expand("color", " red "),
            vec![("color".to_string(), Expanded::Set("red".to_string()))]
        );
    }
}
