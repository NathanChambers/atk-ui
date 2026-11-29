use crate::{
    Result, preview,
    project::{Document, identifier, text},
    render,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Route,
    Text,
    DistinctActionLabels,
}

struct Check<'a> {
    id: &'a str,
    screen: &'a str,
    kind: Kind,
    target: Option<&'a str>,
    expected: &'a str,
}

pub(crate) fn check(mut document: Document, request: &Value) -> Result<Value> {
    let checks = parse_checks(request)?;
    let mut findings = Vec::new();
    let mut passed = true;
    for check in &checks {
        if let Some(finding) = inspect(&mut document, check)? {
            passed &= finding["severity"] != "error";
            findings.push(finding);
        }
    }
    Ok(
        json!({"revision":document.revision,"passed":passed,"checked":checks.len(),"findings":findings}),
    )
}

fn parse_checks(request: &Value) -> Result<Vec<Check<'_>>> {
    let checks = request["checks"]
        .as_array()
        .ok_or("checks must be an array")?;
    if !(1..=128).contains(&checks.len()) {
        return Err("Expected 1 to 128 checks".into());
    }

    let mut ids = BTreeSet::new();
    let mut parsed = Vec::with_capacity(checks.len());
    for value in checks {
        let id = identifier(text(value, "id")?, "Check ID")?;
        if !ids.insert(id) {
            return Err(format!("Duplicate check ID {id}").into());
        }

        let screen = identifier(text(value, "screen")?, "Screen ID")?;
        let kind = match value["kind"].as_str() {
            Some("route") => Kind::Route,
            Some("text") => Kind::Text,
            Some("distinct_action_labels") => Kind::DistinctActionLabels,
            _ => {
                return Err(format!(
                    "Check {id}: kind must be route, text, or distinct_action_labels"
                )
                .into());
            }
        };
        let (target, expected, fields) = match kind {
            Kind::Route => {
                let target = identifier(text(value, "target")?, "Action ID")?;
                let expected = identifier(text(value, "expect")?, "Destination screen ID")?;
                (Some(target), expected, 5)
            }
            Kind::Text => {
                let target = text(value, "target")?;
                let (element, child) = target.split_once('/').unwrap_or((target, target));
                identifier(element, "Element ID")?;
                identifier(child, "Element ID")?;
                let expected = value["expect"]
                    .as_str()
                    .ok_or("expect must be a string for a text check")?;
                (Some(target), expected, 5)
            }
            Kind::DistinctActionLabels => (None, "distinct nonempty action labels", 3),
        };
        if value
            .as_object()
            .is_none_or(|object| object.len() != fields)
        {
            return Err(format!("Check {id}: unexpected fields").into());
        }
        parsed.push(Check {
            id,
            screen,
            kind,
            target,
            expected,
        });
    }
    Ok(parsed)
}

fn inspect(document: &mut Document, check: &Check<'_>) -> Result<Option<Value>> {
    document.preview = preview::Preview {
        screen: Some(check.screen.to_owned()),
        ..Default::default()
    };
    let screen = match document.screen(check.screen) {
        Ok(screen) => screen,
        Err(error) => {
            return Ok(Some(finding(
                check,
                "error",
                json!({"error":error.to_string()}),
            )));
        }
    };

    let result = match check.kind {
        Kind::Route => {
            let observed = match preview::apply(document, &json!({"target":check.target})) {
                Ok(()) => json!(preview::screen_id(document)),
                Err(error) => json!({"error":error.to_string()}),
            };
            (observed != check.expected).then(|| finding(check, "error", observed))
        }
        Kind::Text => {
            let values = preview::control_values(document, screen);
            let elements = render::visible_elements(document, screen, &values)?;
            let observed = elements
                .iter()
                .find(|element| {
                    element["id"].as_str() == check.target && element["type"] != "hotspot"
                })
                .and_then(|element| element["text"].as_str());
            (observed != Some(check.expected)).then(|| finding(check, "error", json!(observed)))
        }
        Kind::DistinctActionLabels => {
            let values = preview::control_values(document, screen);
            let elements = render::visible_elements(document, screen, &values)?;
            let duplicates = duplicate_labels(&elements);
            (!duplicates.is_empty()).then(|| finding(check, "warning", json!(duplicates)))
        }
    };
    Ok(result)
}

fn duplicate_labels(elements: &[Value]) -> Vec<Value> {
    let mut labels = BTreeMap::<String, Vec<&str>>::new();
    for element in elements {
        let press_action = matches!(element["type"].as_str(), Some("button" | "hotspot"))
            && element["action"].is_object();
        if !press_action {
            continue;
        }
        let Some(label) = element["text"]
            .as_str()
            .map(str::trim)
            .filter(|label| !label.is_empty())
        else {
            continue;
        };
        if let Some(target) = element["id"].as_str() {
            labels.entry(label.to_lowercase()).or_default().push(target);
        }
    }
    labels
        .into_iter()
        .filter(|(_, targets)| targets.len() > 1)
        .map(|(label, targets)| json!({"label":label,"targets":targets}))
        .collect()
}

fn finding(check: &Check<'_>, severity: &str, observed: Value) -> Value {
    let mut value = json!({"id":check.id,"screen":check.screen,"kind":check.kind,
        "expected":check.expected,"observed":observed,"severity":severity});
    if let Some(target) = check.target {
        value["target"] = json!(target);
    }
    value
}
