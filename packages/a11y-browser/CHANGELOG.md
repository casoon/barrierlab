# Changelog

All notable changes to `@casoon/a11y-browser` are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- **Rendering columns:** with `rendering: true` the scan reads the text of `::before` and `::after` (`before`, `after`) where it can enter a name or description, and `text-transform` (`flags` bits 6 and 7). Names then match the rendered text; a button named only by `::before` text is no longer reported as unnamed.

### Changed

- **Dependencies:** needs a `@casoon/a11y-wasm` with `withGeneratedText`.

## [0.3.0] - 2026-12-31

### Changed

- **Dependencies:** needs `@casoon/a11y-wasm` 0.20 and, for the visual columns, `@casoon/visual-wasm` 0.3.

## [0.2.0] - 2026-12-25

### Changed

- **Dependencies:** needs `@casoon/a11y-wasm` 0.19 and, for the visual columns, `@casoon/visual-wasm` 0.2.
- **Rendering columns:** `bounds` are document coordinates, so scrolling no longer drops targets above the window or marks content there as visually hidden.
- **Rendering columns:** `flags` carry `display: inline` (bit 4) and `contents` (bit 5).
- **Report types:** match `a11y-report`: `Finding.basis`, `rule_name`, `role`, `name`, `RuleRun.viewport`, `wcag`, `Report.schema`, `inputs` and source positions; `rule_runs` is optional, as it is omitted when empty.
- **Visual columns:** follow the calibrated collector of `visual-audit`: fixed and clipping containers, boxes outside the window, one box per text line, `fontSizes` for `@casoon/visual-wasm`. `nodeIds` of text lines end in `::text`; findings still point at the element's arena index.

### Fixed

- **Geometry:** boxes are collected for pointer targets outside the tab order, open modals and images inside targets, which removes false `targets/size` findings on image links.
- **Tab order:** `disabled` and `fieldset disabled` win over `tabindex`, `contenteditable` and media with `controls` are reachable, and `tabindex` is parsed as HTML defines it.
- **Focus measurement:** an element that already has the focus is no longer compared with its own focused state.
- **Live mode and reports:** `untested` and `pass` findings no longer count into the severity totals, and a report without `rule_runs` no longer throws.
