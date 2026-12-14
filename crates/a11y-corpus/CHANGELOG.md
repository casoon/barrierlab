# Changelog

Alle nennenswerten Änderungen an `a11y-corpus` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

### Changed

- **Korpus:** Zwei Erwartungen folgen den Regeländerungen von `a11y-rules` 0.31.7 und 0.31.8: `aria/required-children-missing` besteht für `div#branch-list` in `content_lists_broken` (loser Text neben einem `listitem` ist keine fremde Rolle), `inert/dialog-inert` besteht für `div#help-dlg` in `aria_dialogs_live_broken` (ein `role="dialog"` unter `inert` ist der Ruhezustand eines Overlays; casoon/astro-post-audit#149, #150).

### Added

- **Korpus:** Neue Crate mit 231 Fällen aus `auditmysite/tests/fixtures/detection_corpus` (Regelkennungen aus `a11y-rules`), eingebettet aus `corpus/`; `cases()` liefert Name, HTML und typisierte Erwartungen (`Verdict`, `occurrences`, `requires`). Hostspezifische Kennungen und `audit_exclude_*` bleiben beim Host `requires` nennt die Datenschicht der Regel (`tier:semantics`, `tier:rendering`, `tier:stylesheets`) und Sonden (`probe:paste`) (casoon/barrierlab#293).
