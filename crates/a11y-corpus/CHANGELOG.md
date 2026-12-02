# Changelog

Alle nennenswerten Änderungen an `a11y-corpus` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

### Added

- **Korpus:** Neue Crate mit 231 Fällen aus `auditmysite/tests/fixtures/detection_corpus` (Regelkennungen aus `a11y-rules`), eingebettet aus `corpus/`; `cases()` liefert Name, HTML und typisierte Erwartungen (`Verdict`, `occurrences`, `requires`). Hostspezifische Kennungen und `audit_exclude_*` bleiben beim Host `requires` nennt die Datenschicht der Regel (`tier:semantics`, `tier:rendering`, `tier:stylesheets`) und Sonden (`probe:paste`) (casoon/barrierlab#293).
