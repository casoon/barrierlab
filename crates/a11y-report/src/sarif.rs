//! SARIF 2.1.0 export, for GitHub Code Scanning and other consumers (feature
//! `sarif`).
//!
//! [`SarifBuilder`] turns findings into one run:
//!
//! - A `Fail` or `Review` finding is a `result`.
//! - An `Untested` finding, a rule that did not run and an [`InputNote`] are
//!   `toolExecutionNotifications` of the single invocation, never results, so
//!   a viewer cannot read them as a pass or as an alert.
//! - A `Pass` finding is left out.
//!
//! `executionSuccessful` is `false` as soon as one notification has level
//! `error`.
//!
//! # Defaults and their replacements
//!
//! | What | Default | Replaced by |
//! |---|---|---|
//! | level of a result | by outcome: `Fail` is `error`, `Review` is `warning` ([`Level::from_outcome`]) | [`SarifBuilder::level`] |
//! | rule metadata | `rule_name` (else the id) as short description, `help`, `help_url` of the first finding | [`SarifBuilder::rules`] |
//! | artifact URI | `Location::file`, percent-encoded, relative to `%SRCROOT%`; an absolute path becomes a `file://` URI | [`SarifBuilder::artifact_uri`] |
//! | fingerprint | none | [`SarifBuilder::fingerprint`], [`SarifBuilder::fingerprint_with`] |
//!
//! `Location::url` is not used as an artifact URI: GitHub rejects URIs whose
//! scheme differs from the checkout's. A host that audits URLs supplies a
//! relative path through [`SarifBuilder::artifact_uri`].
//!
//! # The default fingerprint
//!
//! [`SarifBuilder::fingerprint`] writes `<id>:<n>`. `<id>` is
//! [`FindingId::new`] of the rule and the selector, which equals
//! [`Finding::id`] except that a source position does not enter it: an edit
//! above a finding must not reopen the alert. `<n>` counts, in the order the
//! findings were added, the results of one artifact with the same `<id>`.
//!
//! Its limits: `Location::node`, the position and the message do not enter
//! `<id>`, and digits in a selector are normalised. Findings of one rule in one
//! artifact that have no selector (node or position only), or whose selectors
//! differ only in digits, are told apart by `<n>` alone, so fixing one of them
//! can move its number to another. The value does not contain the artifact.
//! A host that can do better, for instance with the message, passes its own
//! derivation to [`SarifBuilder::fingerprint_with`].
//!
//! ```
//! use a11y_report::sarif::SarifBuilder;
//! use a11y_report::{Finding, Location, NotRun, Report, RuleRun};
//!
//! let mut report = Report::new();
//! report.push(
//!     Finding::fail("images/alt-missing", "The image has no alt attribute.")
//!         .at(Location::file("about/index.html").with_selector("main > img")),
//! );
//! report.record(RuleRun::not_run("contrast/text", NotRun::CapabilityMissing));
//!
//! let mut sarif = SarifBuilder::new("my-tool").fingerprint("myTool/v1");
//! sarif.report(&report);
//! let log = sarif.build();
//!
//! let run = &log["runs"][0];
//! assert_eq!(run["results"].as_array().unwrap().len(), 1);
//! assert_eq!(run["results"][0]["level"], "error");
//! let notes = &run["invocations"][0]["toolExecutionNotifications"];
//! assert_eq!(notes[0]["associatedRule"]["id"], "contrast/text");
//! // Pretty-printed JSON:
//! let text = format!("{log:#}");
//! # assert!(text.starts_with('{'));
//! ```

use std::collections::{BTreeMap, HashMap};

use serde_json::{Map, Value, json};

use crate::{Finding, FindingId, InputNote, Location, NotRun, Outcome, Report, RuleRun, Severity};

const SCHEMA: &str =
    "https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/os/schemas/sarif-schema-2.1.0.json";

/// The SARIF level of a result, a notification or a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
    Note,
}

impl Level {
    /// The default: `Fail` is `error`, `Review` is `warning`. `Pass` and
    /// `Untested` are never results; they map to `note`.
    pub fn from_outcome(outcome: Outcome) -> Self {
        match outcome {
            Outcome::Fail => Level::Error,
            Outcome::Review => Level::Warning,
            Outcome::Pass | Outcome::Untested => Level::Note,
        }
    }

    /// `Critical` and `High` are `error`, `Medium` is `warning`, `Low` is `note`.
    pub fn from_severity(severity: Severity) -> Self {
        match severity {
            Severity::Critical | Severity::High => Level::Error,
            Severity::Medium => Level::Warning,
            Severity::Low => Level::Note,
        }
    }

    /// The word SARIF uses.
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Error => "error",
            Level::Warning => "warning",
            Level::Note => "note",
        }
    }
}

/// How the columns of `Location::position` are counted (`run.columnKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ColumnKind {
    Utf16CodeUnits,
    UnicodeCodePoints,
}

/// Metadata of one rule (`tool.driver.rules[]`). Only what is set is written;
/// the id comes from the findings.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct RuleMetadata {
    pub name: Option<String>,
    pub short_description: Option<String>,
    pub full_description: Option<String>,
    pub help: Option<String>,
    pub help_uri: Option<String>,
    pub default_level: Option<Level>,
    pub tags: Vec<String>,
    /// Further entries of the rule's `properties`.
    pub properties: Map<String, Value>,
}

impl RuleMetadata {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn with_short_description(mut self, text: impl Into<String>) -> Self {
        self.short_description = Some(text.into());
        self
    }

    pub fn with_full_description(mut self, text: impl Into<String>) -> Self {
        self.full_description = Some(text.into());
        self
    }

    pub fn with_help(mut self, text: impl Into<String>) -> Self {
        self.help = Some(text.into());
        self
    }

    pub fn with_help_uri(mut self, uri: impl Into<String>) -> Self {
        self.help_uri = Some(uri.into());
        self
    }

    pub fn with_default_level(mut self, level: Level) -> Self {
        self.default_level = Some(level);
        self
    }

    pub fn with_tags(mut self, tags: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.tags = tags.into_iter().map(Into::into).collect();
        self
    }

    pub fn with_property(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.properties.insert(key.into(), value.into());
        self
    }

    /// What is written when the host sets no [`SarifBuilder::rules`].
    fn of(finding: &Finding) -> Self {
        RuleMetadata {
            short_description: Some(
                finding
                    .rule_name
                    .clone()
                    .unwrap_or_else(|| finding.rule_id.clone()),
            ),
            help: finding.help.clone(),
            help_uri: finding.help_url.clone(),
            ..Default::default()
        }
    }

    fn to_value(&self, id: &str) -> Value {
        let mut rule = json!({ "id": id });
        if let Some(name) = &self.name {
            rule["name"] = json!(name);
        }
        for (key, text) in [
            ("shortDescription", &self.short_description),
            ("fullDescription", &self.full_description),
            ("help", &self.help),
        ] {
            if let Some(text) = text {
                rule[key] = json!({ "text": text });
            }
        }
        if let Some(uri) = &self.help_uri {
            rule["helpUri"] = json!(uri);
        }
        if let Some(level) = self.default_level {
            rule["defaultConfiguration"] = json!({ "level": level.as_str() });
        }
        let mut properties = self.properties.clone();
        if !self.tags.is_empty() {
            properties.insert("tags".into(), json!(self.tags));
        }
        if !properties.is_empty() {
            rule["properties"] = Value::Object(properties);
        }
        rule
    }
}

/// An entry of `run.artifacts`. A location whose artifact URI equals `uri`
/// carries the artifact's index.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Artifact {
    /// Written as given: an already encoded URI reference.
    pub uri: String,
    pub description: Option<String>,
    /// SARIF role names, such as `analysisTarget`.
    pub roles: Vec<String>,
}

impl Artifact {
    pub fn new(uri: impl Into<String>) -> Self {
        Artifact {
            uri: uri.into(),
            description: None,
            roles: Vec::new(),
        }
    }

    pub fn with_description(mut self, text: impl Into<String>) -> Self {
        self.description = Some(text.into());
        self
    }

    pub fn with_role(mut self, role: impl Into<String>) -> Self {
        self.roles.push(role.into());
        self
    }
}

/// An entry of `toolExecutionNotifications`: something the run has to say
/// about itself, not a result.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Notification {
    pub level: Level,
    pub message: String,
    /// `descriptor.id`: the kind of notification.
    pub descriptor_id: String,
    /// `associatedRule.id`.
    pub rule_id: Option<String>,
    pub location: Option<Location>,
    pub properties: Map<String, Value>,
}

impl Notification {
    pub fn new(level: Level, descriptor_id: impl Into<String>, message: impl Into<String>) -> Self {
        Notification {
            level,
            message: message.into(),
            descriptor_id: descriptor_id.into(),
            rule_id: None,
            location: None,
            properties: Map::new(),
        }
    }

    pub fn with_rule_id(mut self, id: impl Into<String>) -> Self {
        self.rule_id = Some(id.into());
        self
    }

    pub fn at(mut self, location: Location) -> Self {
        self.location = Some(location);
        self
    }

    pub fn with_property(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.properties.insert(key.into(), value.into());
        self
    }

    /// The notification for a rule that did not run, `None` for one that ran.
    /// The level is `error` for `Errored`, `warning` for `CapabilityMissing`,
    /// `note` otherwise.
    pub fn not_run(run: &RuleRun) -> Option<Self> {
        let why = run.not_run?;
        let level = match why {
            NotRun::Errored => Level::Error,
            NotRun::CapabilityMissing => Level::Warning,
            NotRun::Disabled | NotRun::NotApplicable => Level::Note,
        };
        let status = wire_name(&why);
        let mut message = format!("rule {} did not run ({status})", run.rule_id);
        if let Some(reason) = &run.reason {
            message.push_str(": ");
            message.push_str(reason);
        }
        let mut notification = Notification::new(level, "rule-not-run", message)
            .with_rule_id(&run.rule_id)
            .with_property("status", status);
        if let Some(viewport) = &run.viewport {
            notification = notification.with_property("viewport", viewport.clone());
        }
        if !run.wcag.is_empty() {
            notification = notification.with_property("wcag", run.wcag.clone());
        }
        Some(notification)
    }

    /// The `warning` for an incomplete input, with descriptor `input.<kind>`.
    pub fn input(note: &InputNote) -> Self {
        let kind = wire_name(&note.kind);
        let mut message = String::from("incomplete input");
        for part in [&note.subject, &note.detail].into_iter().flatten() {
            message.push_str(": ");
            message.push_str(part);
        }
        Notification::new(Level::Warning, format!("input.{kind}"), message)
    }
}

/// The `snake_case` name a unit variant has in the JSON contract.
fn wire_name<T: serde::Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(Value::String(name)) => name,
        _ => unreachable!("unit variants serialise as strings"),
    }
}

enum Entry {
    Finding(Box<Finding>),
    Notification(Box<Notification>),
}

type LevelFn<'a> = Box<dyn FnMut(&Finding) -> Level + 'a>;
type RuleFn<'a> = Box<dyn FnMut(&Finding) -> RuleMetadata + 'a>;
type UriFn<'a> = Box<dyn FnMut(&Location) -> Option<String> + 'a>;
type FingerprintFn<'a> = Box<dyn FnMut(&Finding) -> String + 'a>;
type PropertiesFn<'a> = Box<dyn FnMut(&Finding) -> Map<String, Value> + 'a>;

enum Derivation<'a> {
    Default,
    Host(FingerprintFn<'a>),
}

/// Builds a SARIF 2.1.0 log with one run. Configure it, add findings and
/// notifications, then call [`build`](Self::build). The order of configuration
/// and additions does not matter; results and notifications keep the order in
/// which they were added.
pub struct SarifBuilder<'a> {
    name: String,
    version: Option<String>,
    information_uri: Option<String>,
    column_kind: Option<ColumnKind>,
    run_properties: Map<String, Value>,
    artifacts: Vec<Artifact>,
    level: LevelFn<'a>,
    rules: RuleFn<'a>,
    artifact_uri: UriFn<'a>,
    fingerprints: Vec<(String, Derivation<'a>)>,
    result_properties: PropertiesFn<'a>,
    logical_locations: bool,
    entries: Vec<Entry>,
}

impl<'a> SarifBuilder<'a> {
    /// A run of the tool `name` (`tool.driver.name`).
    pub fn new(name: impl Into<String>) -> Self {
        SarifBuilder {
            name: name.into(),
            version: None,
            information_uri: None,
            column_kind: None,
            run_properties: Map::new(),
            artifacts: Vec::new(),
            level: Box::new(|f| Level::from_outcome(f.outcome)),
            rules: Box::new(RuleMetadata::of),
            artifact_uri: Box::new(|_| None),
            fingerprints: Vec::new(),
            result_properties: Box::new(|_| Map::new()),
            logical_locations: true,
            entries: Vec::new(),
        }
    }

    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }

    pub fn information_uri(mut self, uri: impl Into<String>) -> Self {
        self.information_uri = Some(uri.into());
        self
    }

    pub fn column_kind(mut self, kind: ColumnKind) -> Self {
        self.column_kind = Some(kind);
        self
    }

    /// Adds an entry to `run.properties`.
    pub fn run_property(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.run_properties.insert(key.into(), value.into());
        self
    }

    /// Adds an entry to `run.artifacts`; a second one with the same URI is
    /// ignored.
    pub fn artifact(&mut self, artifact: Artifact) {
        if !self.artifacts.iter().any(|a| a.uri == artifact.uri) {
            self.artifacts.push(artifact);
        }
    }

    /// The level of each result.
    pub fn level(mut self, level: impl FnMut(&Finding) -> Level + 'a) -> Self {
        self.level = Box::new(level);
        self
    }

    /// The metadata of each rule that has a result, asked once per rule id with
    /// its first finding.
    pub fn rules(mut self, rules: impl FnMut(&Finding) -> RuleMetadata + 'a) -> Self {
        self.rules = Box::new(rules);
        self
    }

    /// Overrides the artifact URI of a location. The returned URI reference is
    /// written as given, without `uriBaseId`; `None` keeps the default.
    pub fn artifact_uri(mut self, uri: impl FnMut(&Location) -> Option<String> + 'a) -> Self {
        self.artifact_uri = Box::new(uri);
        self
    }

    /// Writes `partialFingerprints[key]` with the default derivation, see the
    /// [module documentation](self). Each call adds a key.
    pub fn fingerprint(mut self, key: impl Into<String>) -> Self {
        self.fingerprints.push((key.into(), Derivation::Default));
        self
    }

    /// Writes `partialFingerprints[key]` with the host's value. `value` is
    /// called once per result, in the order of the results, so it can count
    /// occurrences. Each call adds a key.
    pub fn fingerprint_with(
        mut self,
        key: impl Into<String>,
        value: impl FnMut(&Finding) -> String + 'a,
    ) -> Self {
        self.fingerprints
            .push((key.into(), Derivation::Host(Box::new(value))));
        self
    }

    /// The `properties` of each result; an empty map writes none.
    pub fn result_properties(
        mut self,
        properties: impl FnMut(&Finding) -> Map<String, Value> + 'a,
    ) -> Self {
        self.result_properties = Box::new(properties);
        self
    }

    /// Leaves out `logicalLocations`, which otherwise name the selector of a
    /// location (preceded by its URL, if it has one, in `fullyQualifiedName`).
    pub fn without_logical_locations(mut self) -> Self {
        self.logical_locations = false;
        self
    }

    /// Adds one finding: a result, a notification (`Untested`) or nothing
    /// (`Pass`).
    pub fn finding(&mut self, finding: &Finding) {
        match finding.outcome {
            Outcome::Fail | Outcome::Review => {
                self.entries.push(Entry::Finding(Box::new(finding.clone())));
            }
            Outcome::Untested => {
                let mut notification = Notification::new(
                    Level::Note,
                    &finding.rule_id,
                    format!("not evaluated: {}", finding.message),
                );
                notification.location = Some(finding.location.clone());
                self.notification(notification);
            }
            Outcome::Pass => {}
        }
    }

    pub fn notification(&mut self, notification: Notification) {
        self.entries
            .push(Entry::Notification(Box::new(notification)));
    }

    /// Adds the findings, the rules that did not run and the input notes of a
    /// report.
    pub fn report(&mut self, report: &Report) {
        for finding in &report.findings {
            self.finding(finding);
        }
        for notification in report.rule_runs.iter().filter_map(Notification::not_run) {
            self.notification(notification);
        }
        for note in &report.inputs {
            self.notification(Notification::input(note));
        }
    }

    /// The log. `format!("{log:#}")` pretty-prints it.
    pub fn build(mut self) -> Value {
        let entries = std::mem::take(&mut self.entries);

        let mut first: BTreeMap<&str, &Finding> = BTreeMap::new();
        for entry in &entries {
            if let Entry::Finding(finding) = entry {
                first.entry(&finding.rule_id).or_insert(finding);
            }
        }
        let rules: Vec<Value> = first
            .iter()
            .map(|(id, finding)| (self.rules)(finding).to_value(id))
            .collect();
        let rule_index: HashMap<&str, usize> = first.keys().copied().zip(0..).collect();

        let mut seen: HashMap<(Option<String>, FindingId), usize> = HashMap::new();
        let mut results = Vec::new();
        let mut notifications = Vec::new();
        let mut successful = true;
        for entry in &entries {
            match entry {
                Entry::Finding(finding) => {
                    let (location, uri) = self.location(&finding.location);
                    let mut result = json!({
                        "ruleId": finding.rule_id,
                        "ruleIndex": rule_index[finding.rule_id.as_str()],
                        "level": (self.level)(finding).as_str(),
                        "message": { "text": finding.message },
                        "locations": location,
                    });
                    let mut fingerprints = Map::new();
                    let mut default = None;
                    for (key, derivation) in &mut self.fingerprints {
                        let value = match derivation {
                            Derivation::Host(value) => value(finding),
                            Derivation::Default => default
                                .get_or_insert_with(|| {
                                    let id = FindingId::new(
                                        &finding.rule_id,
                                        finding.location.selector.as_deref(),
                                    );
                                    let n = seen.entry((uri.clone(), id.clone())).or_insert(0);
                                    *n += 1;
                                    format!("{id}:{n}")
                                })
                                .clone(),
                        };
                        fingerprints.insert(key.clone(), Value::String(value));
                    }
                    if !fingerprints.is_empty() {
                        result["partialFingerprints"] = Value::Object(fingerprints);
                    }
                    let properties = (self.result_properties)(finding);
                    if !properties.is_empty() {
                        result["properties"] = Value::Object(properties);
                    }
                    results.push(result);
                }
                Entry::Notification(n) => {
                    successful &= n.level != Level::Error;
                    let locations = match &n.location {
                        Some(location) => self.location(location).0,
                        None => Vec::new(),
                    };
                    let mut notification = json!({
                        "level": n.level.as_str(),
                        "message": { "text": n.message },
                        "descriptor": { "id": n.descriptor_id },
                        "locations": locations,
                    });
                    if let Some(id) = &n.rule_id {
                        notification["associatedRule"] = json!({ "id": id });
                    }
                    if !n.properties.is_empty() {
                        notification["properties"] = Value::Object(n.properties.clone());
                    }
                    notifications.push(notification);
                }
            }
        }

        let mut driver = json!({ "name": self.name, "rules": rules });
        if let Some(version) = &self.version {
            driver["version"] = json!(version);
        }
        if let Some(uri) = &self.information_uri {
            driver["informationUri"] = json!(uri);
        }
        let mut run = json!({
            "tool": { "driver": driver },
            "invocations": [{
                "executionSuccessful": successful,
                "toolExecutionNotifications": notifications,
            }],
            "results": results,
        });
        if let Some(kind) = self.column_kind {
            run["columnKind"] = json!(match kind {
                ColumnKind::Utf16CodeUnits => "utf16CodeUnits",
                ColumnKind::UnicodeCodePoints => "unicodeCodePoints",
            });
        }
        if !self.artifacts.is_empty() {
            run["artifacts"] = self
                .artifacts
                .iter()
                .map(|artifact| {
                    let mut value = json!({ "location": { "uri": artifact.uri } });
                    if let Some(text) = &artifact.description {
                        value["description"] = json!({ "text": text });
                    }
                    if !artifact.roles.is_empty() {
                        value["roles"] = json!(artifact.roles);
                    }
                    value
                })
                .collect();
        }
        if !self.run_properties.is_empty() {
            run["properties"] = Value::Object(std::mem::take(&mut self.run_properties));
        }
        json!({ "$schema": SCHEMA, "version": "2.1.0", "runs": [run] })
    }

    /// The `locations` array for `location` (empty if there is nothing to point
    /// at) and the artifact URI in it.
    fn location(&mut self, location: &Location) -> (Vec<Value>, Option<String>) {
        let artifact = match (self.artifact_uri)(location) {
            Some(uri) => Some((uri, false)),
            None => location
                .file
                .as_deref()
                .map(|path| (encode_path(path), !path.starts_with('/'))),
        };
        let mut value = Map::new();
        if let Some((uri, relative)) = &artifact {
            let mut physical = json!({ "artifactLocation": { "uri": uri } });
            if *relative {
                physical["artifactLocation"]["uriBaseId"] = json!("%SRCROOT%");
            }
            if let Some(index) = self.artifacts.iter().position(|a| a.uri == *uri) {
                physical["artifactLocation"]["index"] = json!(index);
            }
            if let Some(start) = location.position {
                physical["region"] =
                    json!({ "startLine": start.line, "startColumn": start.column });
                // Both ends are exclusive, in SARIF and in `Location`.
                if let Some(end) = location.end {
                    physical["region"]["endLine"] = json!(end.line);
                    physical["region"]["endColumn"] = json!(end.column);
                }
            }
            value.insert("physicalLocation".into(), physical);
        }
        if let Some(selector) = location
            .selector
            .as_ref()
            .filter(|_| self.logical_locations)
        {
            let qualified = match &location.url {
                Some(url) => format!("{url} {selector}"),
                None => selector.clone(),
            };
            value.insert(
                "logicalLocations".into(),
                json!([{ "name": selector, "fullyQualifiedName": qualified, "kind": "element" }]),
            );
        }
        let locations = if value.is_empty() {
            Vec::new()
        } else {
            vec![Value::Object(value)]
        };
        (locations, artifact.map(|(uri, _)| uri))
    }
}

/// Percent-encodes a path for use as a URI reference (`/` is kept); an absolute
/// path becomes a `file://` URI.
fn encode_path(path: &str) -> String {
    let mut out = String::new();
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                out.push(char::from(byte));
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    if path.starts_with('/') {
        format!("file://{out}")
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{InputKind, SourcePosition};

    fn run(builder: SarifBuilder<'_>) -> Value {
        builder.build()["runs"][0].clone()
    }

    fn with(mut builder: SarifBuilder<'_>, findings: impl IntoIterator<Item = Finding>) -> Value {
        for finding in findings {
            builder.finding(&finding);
        }
        run(builder)
    }

    fn fail(rule: &str, location: Location) -> Finding {
        Finding::fail(rule, "m").at(location)
    }

    #[test]
    fn empty_log() {
        let log = SarifBuilder::new("t").build();
        assert_eq!(log["version"], "2.1.0");
        assert_eq!(log["$schema"], SCHEMA);
        assert_eq!(
            log["runs"][0],
            json!({
                "tool": { "driver": { "name": "t", "rules": [] } },
                "invocations": [{ "executionSuccessful": true, "toolExecutionNotifications": [] }],
                "results": [],
            })
        );
    }

    #[test]
    fn tool_run_properties_and_artifacts() {
        let mut builder = SarifBuilder::new("t")
            .version("1.2.3")
            .information_uri("https://example.com/t")
            .column_kind(ColumnKind::Utf16CodeUnits)
            .run_property("locationStrategy", "page-pseudo-path")
            .artifact_uri(|_| Some("pages/b".into()));
        builder.artifact(Artifact::new("pages/a"));
        builder.artifact(
            Artifact::new("pages/b")
                .with_description("Page B")
                .with_role("analysisTarget"),
        );
        builder.artifact(Artifact::new("pages/b"));
        let run = with(builder, [fail("r", Location::default())]);
        let driver = &run["tool"]["driver"];
        assert_eq!(driver["version"], "1.2.3");
        assert_eq!(driver["informationUri"], "https://example.com/t");
        assert_eq!(run["columnKind"], "utf16CodeUnits");
        assert_eq!(run["properties"]["locationStrategy"], "page-pseudo-path");
        assert_eq!(
            run["artifacts"],
            json!([
                { "location": { "uri": "pages/a" } },
                { "location": { "uri": "pages/b" },
                  "description": { "text": "Page B" },
                  "roles": ["analysisTarget"] },
            ])
        );
        assert_eq!(
            run["results"][0]["locations"][0]["physicalLocation"]["artifactLocation"],
            json!({ "uri": "pages/b", "index": 1 })
        );
    }

    #[test]
    fn rules_are_sorted_indexed_and_described_once() {
        let mut calls = 0;
        let builder = SarifBuilder::new("t").rules(|f| {
            calls += 1;
            RuleMetadata::new()
                .with_name("n")
                .with_short_description(f.message.clone())
                .with_full_description("full")
                .with_help("help")
                .with_help_uri("https://example.com")
                .with_default_level(Level::Note)
                .with_tags(["a11y"])
                .with_property("precision", "high")
        });
        let run = with(
            builder,
            [
                fail("z", Location::default()),
                Finding::fail("a", "first"),
                Finding::fail("a", "second"),
                Finding::untested("m", "not a result"),
            ],
        );
        assert_eq!(calls, 2);
        let rules = run["tool"]["driver"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 2);
        assert_eq!(
            rules[0],
            json!({
                "id": "a",
                "name": "n",
                "shortDescription": { "text": "first" },
                "fullDescription": { "text": "full" },
                "help": { "text": "help" },
                "helpUri": "https://example.com",
                "defaultConfiguration": { "level": "note" },
                "properties": { "tags": ["a11y"], "precision": "high" },
            })
        );
        let indexes: Vec<_> = run["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["ruleIndex"].as_u64().unwrap())
            .collect();
        assert_eq!(indexes, [1, 0, 0]);
    }

    #[test]
    fn default_rule_metadata_comes_from_the_finding() {
        let finding = Finding::fail("r", "m")
            .with_help("do it")
            .with_help_url("https://example.com/r");
        let run = with(SarifBuilder::new("t"), [finding]);
        assert_eq!(
            run["tool"]["driver"]["rules"][0],
            json!({
                "id": "r",
                "shortDescription": { "text": "r" },
                "help": { "text": "do it" },
                "helpUri": "https://example.com/r",
            })
        );
    }

    #[test]
    fn only_problems_are_results() {
        let run = with(
            SarifBuilder::new("t"),
            [
                Finding::fail("f", "m"),
                Finding::review("v", "m"),
                Finding::pass("p", "m"),
                Finding::untested("u", "look yourself").at(Location::file("a.html")),
            ],
        );
        let results = run["results"].as_array().unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0]["level"], "error");
        assert_eq!(results[1]["level"], "warning");
        let notes = run["invocations"][0]["toolExecutionNotifications"]
            .as_array()
            .unwrap();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0]["level"], "note");
        assert_eq!(notes[0]["message"]["text"], "not evaluated: look yourself");
        assert_eq!(notes[0]["descriptor"]["id"], "u");
        assert_eq!(
            notes[0]["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
            "a.html"
        );
    }

    #[test]
    fn what_did_not_run_is_a_notification() {
        let mut report = Report::new();
        report.record(RuleRun::ran("ok", 0));
        report.record(
            RuleRun::not_run("contrast", NotRun::CapabilityMissing)
                .with_reason("no rendering")
                .with_wcag(["1.4.3"])
                .in_viewport("mobile"),
        );
        report.record(RuleRun::not_run("off", NotRun::Disabled));
        report.record(RuleRun::not_run("video", NotRun::NotApplicable));
        report.note_input(
            InputNote::new(InputKind::StylesheetUnavailable)
                .with_subject("site.css")
                .with_detail("HTTP 404"),
        );
        let mut builder = SarifBuilder::new("t");
        builder.report(&report);
        let result = run(builder);
        assert_eq!(result["results"], json!([]));
        let invocation = &result["invocations"][0];
        assert_eq!(invocation["executionSuccessful"], true);
        let notes = invocation["toolExecutionNotifications"].as_array().unwrap();
        assert_eq!(notes.len(), 4);
        assert_eq!(
            notes[0],
            json!({
                "level": "warning",
                "message": { "text": "rule contrast did not run (capability_missing): no rendering" },
                "descriptor": { "id": "rule-not-run" },
                "associatedRule": { "id": "contrast" },
                "locations": [],
                "properties": { "status": "capability_missing", "viewport": "mobile", "wcag": ["1.4.3"] },
            })
        );
        assert_eq!(notes[1]["level"], "note");
        assert_eq!(notes[2]["level"], "note");
        assert_eq!(notes[3]["level"], "warning");
        assert_eq!(notes[3]["descriptor"]["id"], "input.stylesheet_unavailable");
        assert_eq!(
            notes[3]["message"]["text"],
            "incomplete input: site.css: HTTP 404"
        );

        let mut builder = SarifBuilder::new("t");
        builder.notification(
            Notification::not_run(&RuleRun::not_run("boom", NotRun::Errored)).unwrap(),
        );
        assert_eq!(run(builder)["invocations"][0]["executionSuccessful"], false);
    }

    #[test]
    fn levels_are_the_callers_choice() {
        let builder = SarifBuilder::new("t").level(|f| match f.outcome {
            Outcome::Review => Level::Note,
            _ => Level::from_severity(f.severity),
        });
        let run = with(
            builder,
            [
                Finding::fail("a", "m").with_severity(Severity::Critical),
                Finding::fail("b", "m").with_severity(Severity::Medium),
                Finding::fail("c", "m").with_severity(Severity::Low),
                Finding::review("d", "m").with_severity(Severity::High),
            ],
        );
        let levels: Vec<_> = run["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["level"].as_str().unwrap())
            .collect();
        assert_eq!(levels, ["error", "warning", "note", "note"]);
    }

    #[test]
    fn file_position_and_selector_become_locations() {
        let at = Location::file("a b/ü.html")
            .with_position(SourcePosition::new(2, 3, 10))
            .with_end(SourcePosition::new(4, 5, 30))
            .with_selector("main > img")
            .with_url("https://example.com/a");
        let run = with(
            SarifBuilder::new("t"),
            [
                fail("r", at),
                fail("r", Location::file("/abs/x.html")),
                fail("r", Location::default().with_selector("p")),
                fail("r", Location::node("7")),
            ],
        );
        assert_eq!(
            run["results"][0]["locations"],
            json!([{
                "physicalLocation": {
                    "artifactLocation": { "uri": "a%20b/%C3%BC.html", "uriBaseId": "%SRCROOT%" },
                    "region": { "startLine": 2, "startColumn": 3, "endLine": 4, "endColumn": 5 },
                },
                "logicalLocations": [{
                    "name": "main > img",
                    "fullyQualifiedName": "https://example.com/a main > img",
                    "kind": "element",
                }],
            }])
        );
        assert_eq!(
            run["results"][1]["locations"][0]["physicalLocation"]["artifactLocation"],
            json!({ "uri": "file:///abs/x.html" })
        );
        assert_eq!(
            run["results"][2]["locations"][0]["logicalLocations"][0]["fullyQualifiedName"],
            "p"
        );
        assert_eq!(run["results"][3]["locations"], json!([]));
    }

    fn fingerprints(findings: impl IntoIterator<Item = Finding>) -> Vec<String> {
        let run = with(SarifBuilder::new("t").fingerprint("k/v1"), findings);
        run["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                r["partialFingerprints"]["k/v1"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect()
    }

    #[test]
    fn default_fingerprint_ignores_position_and_counts_per_artifact() {
        let at = |file: &str, line| {
            fail(
                "r",
                Location::file(file).with_position(SourcePosition::new(line, 1, 0)),
            )
        };
        let id = FindingId::new("r", []);
        assert_eq!(
            fingerprints([at("a", 1), at("a", 9), at("b", 1)]),
            [format!("{id}:1"), format!("{id}:2"), format!("{id}:1")]
        );
        // With a selector the hash is that of `Finding::id`.
        let selected = fail("r", Location::file("a").with_selector("#x"));
        let id = selected.id();
        assert_eq!(fingerprints([selected]), [format!("{id}:1")]);
    }

    #[test]
    fn host_fingerprints_and_no_fingerprint_by_default() {
        let mut n = 0;
        let builder = SarifBuilder::new("t")
            .fingerprint_with("own/v1", move |f| {
                n += 1;
                format!("{}:{n}", f.rule_id)
            })
            .fingerprint("primaryLocationLineHash");
        let run = with(builder, [fail("r", Location::file("a"))]);
        assert_eq!(run["results"][0]["partialFingerprints"]["own/v1"], "r:1");
        assert!(
            run["results"][0]["partialFingerprints"]["primaryLocationLineHash"]
                .as_str()
                .unwrap()
                .starts_with("F-")
        );
        let run = with(SarifBuilder::new("t"), [fail("r", Location::file("a"))]);
        assert!(run["results"][0].get("partialFingerprints").is_none());
    }

    /// The shape of astro-post-audit: levels by severity, the help text as
    /// short description, outcome and selector as result properties.
    #[test]
    fn astro_post_audit_shape() {
        let builder = SarifBuilder::new("astro-post-audit")
            .information_uri("https://github.com/casoon/astro-post-audit")
            .level(|f| Level::from_severity(f.severity))
            .rules(|f| {
                RuleMetadata::new().with_short_description(f.help.clone().unwrap_or_default())
            })
            .result_properties(|f| {
                Map::from_iter([
                    ("outcome".to_owned(), json!(f.outcome.as_str())),
                    ("selector".to_owned(), json!(f.location.selector)),
                ])
            })
            .without_logical_locations();
        let run = with(
            builder,
            [Finding::fail("forms/label-missing", "Missing label")
                .with_severity(Severity::High)
                .at(Location::file("index.html").with_selector("form > input"))],
        );
        assert_eq!(
            run["tool"]["driver"],
            json!({
                "name": "astro-post-audit",
                "informationUri": "https://github.com/casoon/astro-post-audit",
                "rules": [{ "id": "forms/label-missing", "shortDescription": { "text": "" } }],
            })
        );
        assert_eq!(
            run["results"],
            json!([{
                "ruleId": "forms/label-missing",
                "ruleIndex": 0,
                "level": "error",
                "message": { "text": "Missing label" },
                "properties": { "outcome": "fail", "selector": "form > input" },
                "locations": [{ "physicalLocation": { "artifactLocation": {
                    "uri": "index.html", "uriBaseId": "%SRCROOT%" } } }],
            }])
        );
    }

    /// auditmysite reports a URL under a pseudo path and names the element.
    #[test]
    fn auditmysite_pseudo_path_and_selector() {
        let page = "https://example.com/a";
        let mut builder = SarifBuilder::new("auditmysite")
            .artifact_uri(|l| {
                let url = l.url.as_deref()?;
                Some(format!("audited-pages/{}", url.strip_prefix("https://")?))
            })
            .fingerprint_with("auditmysite/v1", |_| "0123:1".into())
            .fingerprint_with("primaryLocationLineHash", |_| "0123:1".into());
        builder.artifact(
            Artifact::new("audited-pages/example.com/a")
                .with_description(format!("Audited page {page}"))
                .with_role("analysisTarget"),
        );
        builder.notification(
            Notification::not_run(&RuleRun::not_run("t", NotRun::CapabilityMissing))
                .unwrap()
                .at(Location::default().with_url(page))
                .with_property("pageUrl", page),
        );
        let run = with(
            builder,
            [fail(
                "1.1.1",
                Location::default().with_url(page).with_selector("img.hero"),
            )],
        );
        let artifact = json!({ "uri": "audited-pages/example.com/a", "index": 0 });
        assert_eq!(
            run["results"][0]["locations"],
            json!([{
                "physicalLocation": { "artifactLocation": artifact },
                "logicalLocations": [{
                    "name": "img.hero",
                    "fullyQualifiedName": "https://example.com/a img.hero",
                    "kind": "element",
                }],
            }])
        );
        assert_eq!(
            run["results"][0]["partialFingerprints"],
            json!({ "auditmysite/v1": "0123:1", "primaryLocationLineHash": "0123:1" })
        );
        let note = &run["invocations"][0]["toolExecutionNotifications"][0];
        assert_eq!(
            note["locations"],
            json!([{ "physicalLocation": { "artifactLocation": artifact } }])
        );
        assert_eq!(note["properties"]["pageUrl"], page);
    }
}
