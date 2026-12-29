# Changelog

Alle nennenswerten Änderungen an `a11y-corpus` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

### Changed

- **Korpus:** `gradient_text_contrast` erwartet für Text, den ein Verlauf füllt (`background-clip: text`), keinen Hinweis `contrast/text-undetermined` mehr: Die Stufen `#0b3d91` und `#6a1b9a` erreichen auf Weiß 10,0:1 und 9,4:1, der Kontrast ist bestimmbar (casoon/auditmysite#1420).
- **Korpus:** `reduced_motion_colour_only` lässt `p.pulse` 60 s statt 6 s pulsieren, damit es bei jeder Messung noch animiert, und erwartet dafür `contrast/text-undetermined` als Prüfhinweis (`a11y-rules` 0.31.10). Mit 6 s hing das Ergebnis davon ab, wann ein Host misst. `target_size_animation` erwartet denselben Hinweis für den noch wachsenden Link `a#slow`.
- **Korpus:** Zwei Erwartungen folgen den Regeländerungen von `a11y-rules` 0.31.7 und 0.31.8: `aria/required-children-missing` besteht für `div#branch-list` in `content_lists_broken` (loser Text neben einem `listitem` ist keine fremde Rolle), `inert/dialog-inert` besteht für `div#help-dlg` in `aria_dialogs_live_broken` (ein `role="dialog"` unter `inert` ist der Ruhezustand eines Overlays; casoon/astro-post-audit#149, #150).

### Added

- **Korpus:** Drei Seiten nach Fällen des GDS accessibility-tool-audit: `structure_visual_only` (Überschrift und Liste nur im Aussehen), `content_table_header_cells` (leere Kopfzelle, zwei Zeilenköpfe ohne `scope`) und `names_beside_the_label` (zwei Labels, `alt=""` mit `title`, Beschriftung als Teil eines längeren Wortes) (casoon/barrierlab#408).
- **Korpus:** Fälle zu `motion/long-animation` (6 s ohne Bedienelement, 4 s, 60 s mit Pause-Knopf) und zu abgedunkeltem Text (`aria-hidden`-Folie, dauerhaft gedimmter Text); `reduced_motion_colour_only` erwartet zusätzlich `motion/long-animation`.
- **Korpus:** Neue Crate mit 231 Fällen aus `auditmysite/tests/fixtures/detection_corpus` (Regelkennungen aus `a11y-rules`), eingebettet aus `corpus/`; `cases()` liefert Name, HTML und typisierte Erwartungen (`Verdict`, `occurrences`, `requires`). Hostspezifische Kennungen und `audit_exclude_*` bleiben beim Host `requires` nennt die Datenschicht der Regel (`tier:semantics`, `tier:rendering`, `tier:stylesheets`) und Sonden (`probe:paste`) (casoon/barrierlab#293).
