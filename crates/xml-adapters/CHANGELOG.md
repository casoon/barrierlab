# Changelog

Alle nennenswerten Änderungen an `xml-adapters` stehen hier. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unreleased]

## [0.2.2] - 2026-12-31

### Changed

- **Performance:** Zeilen- und Spaltenpositionen (`XmlNode::position`) werden beim Aufbau von `XmlDoc` über einen linearen Byte-Cursor statt quadratischer `roxmltree::Document::text_pos_at`-Läufe bestimmt; `XmlNode::with_string_value` vermeidet Allokationen bei einfachen Textknoten, und der Baumaufbau läuft vollständig iterativ ohne Rekursionslimit.

### Fixed

- **Namensräume & Text:** Namensraum-Aufhebungen (`xmlns=""`) erzeugen keine leeren Namensraumknoten oder -bindungen mehr, und leere Textstücke (`<![CDATA[]]>`) spalten benachbarte Textknoten nicht mehr auf.

## [0.2.1] - 2026-12-25

### Fixed

- **roxmltree:** Knoten zweier `XmlDoc`s sind nicht mehr gleich; ein mit dem ersten Dokument benutzter `DocumentCache` liefert für das zweite keine fremden Knoten mehr.

## [0.2.0] - 2026-11-11

### Changed

- **Dependencies:** builds on `xpath-eval` 0.4.0 and `schematron-engine` 0.5.0, whose document traits the adapters implement; no change of its own.

## [0.1.0] - 2026-11-08

### Added

- **roxmltree:** `RngElement` implementiert `relax_ng::Element` für `roxmltree`-Elemente (Text über Kommentare hinweg zusammengefasst, Namensraumbindungen, Fehlerposition) (casoon/barrierlab#75).
- **roxmltree:** `XmlDoc` und `XmlNode` implementieren `xpath_eval::Document` und `Node` und damit `schematron_engine::evaluate`: Namensraum-Achse einschließlich `xml`, Kommentare, Verarbeitungsanweisungen, `xml:id` als ID-Attribut, `XmlNode::position()` (casoon/barrierlab#75).
- **Features:** `relax-ng` und `xpath`, beide standardmäßig an.
