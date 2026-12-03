//! Screenshot- und Geometrieprüfungen für Webseiten.
//!
//! Das Crate vereint vier Disziplinen auf Basis von Screenshot
//! ([`pixel_diff::RgbaView`]) und Layout-Boxen ([`VisualBox`]) und meldet im
//! gemeinsamen Modell von [`a11y_report`]:
//!
//! - [`sample_backdrop`] tastet den Hintergrund einer Box aus dem Screenshot
//!   ab und füllt [`a11y_dom::Backdrop`] für `a11y-rules` — es urteilt nicht
//!   selbst über Kontrast,
//! - Geometrieregeln (`visual/text-overlap`, `visual/viewport-overflow`,
//!   `visual/container-clipped`, `visual/target-size-minimum`,
//!   `visual/fixed-obscures-content`),
//! - deterministische Anomalien auf dem Bild (`visual/blank-viewport`,
//!   `visual/broken-image-box`, `visual/text-edge-clip`),
//! - die Baseline-Entscheidung ([`compare_baseline`], `visual/regression`).
//!
//! # Was ein Befund heißt
//!
//! Nur harte, normdefinierte Geometrie darf `Outcome::Fail` liefern
//! (waagerechter Überlauf bei 320 CSS-px, Zielgröße nach 2.5.8 ohne
//! offene Ausnahme). Jede Heuristik meldet `Outcome::Review`.
//!
//! # Nicht gelaufen ist nicht bestanden
//!
//! ```
//! use a11y_dom::Rect;
//! use visual_audit::{VisualSnapshot, run};
//!
//! let snapshot = VisualSnapshot {
//!     viewport: Rect { x: 0.0, y: 0.0, width: 1280.0, height: 800.0 },
//!     device_pixel_ratio: 1.0,
//!     screenshot: None,
//!     boxes: Vec::new(),
//! };
//! let report = run(&snapshot);
//! assert!(report.findings.is_empty());
//! // Alles blieb ungeprüft — und steht als solches im Bericht.
//! assert_eq!(report.summary.rules_not_run, 8);
//! ```

#![forbid(unsafe_code)]

mod anomalies;
mod backdrop;
mod baseline;
mod geometry;
mod layout;
mod locale;
mod model;
mod pixels;
mod registry;
mod run;

pub use backdrop::{SampleOptions, sample_backdrop, sample_backdrop_with};
pub use baseline::{
    BaselinePolicy, BaselineVerdict, IgnoreRegion, baseline_report, baseline_report_in,
    compare_baseline,
};
pub use geometry::css_to_device_rect;
pub use locale::Locale;
pub use model::{VisualBox, VisualSnapshot};
pub use registry::{METAS, Meta, meta};
pub use run::{run, run_in};
