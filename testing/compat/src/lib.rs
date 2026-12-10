//! Compatibility by observable workflow (issue #8).
//!
//! [`MANIFEST`] (`testing/compat/scenarios.json`) is a versioned list of
//! scenarios: what a client does, the kinds, verbs and subresources it
//! touches, the executor and host it needs, whether kubemu supports it,
//! the script that checks it and the baseline that script compares with.
//! The scripts write one `ID VERDICT` line per scenario they ran to
//! `$COMPAT_RESULTS` (`scripts/compat.sh`); [`report`] joins those lines
//! with the list and with [`UNPORTED`], and [`render`] prints the short
//! human view. Verdicts: `passed`, `diverged` (the check ran and failed),
//! `untested` (no result) and `unsupported` (kubemu does not do it).

use std::collections::BTreeMap;

use kubemu_validation::validation::UNPORTED;
use serde_json::{Value, json};

/// The scenario list.
pub const MANIFEST: &str = include_str!("../scenarios.json");

/// Bumped when the report's shape changes.
pub const REPORT_FORMAT: u64 = 1;

const VERDICTS: [&str; 4] = ["passed", "diverged", "untested", "unsupported"];

/// Parses result lines, `ID VERDICT` with VERDICT `passed` or `diverged`.
/// Blank lines and `#` comments are skipped; a later line for the same ID
/// wins.
pub fn parse_results(text: &str) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match line.split_whitespace().collect::<Vec<_>>()[..] {
            [id, v @ ("passed" | "diverged")] => {
                out.insert(id.to_string(), v.to_string());
            }
            _ => {
                return Err(format!(
                    "bad result line {line:?}: want `ID passed|diverged`"
                ));
            }
        }
    }
    Ok(out)
}

/// The report: the manifest's scenarios with a `verdict` and the `gaps`
/// (validation not ported, from [`UNPORTED`]) of the kinds they use, plus
/// a `summary` of verdicts and the gaps that apply to every kind.
pub fn report(results: &BTreeMap<String, String>) -> Result<Value, String> {
    let manifest: Value = serde_json::from_str(MANIFEST).map_err(|e| e.to_string())?;
    let mut summary: BTreeMap<&str, u64> = VERDICTS.iter().map(|v| (*v, 0)).collect();
    let mut scenarios = Vec::new();
    for s in manifest["scenarios"].as_array().into_iter().flatten() {
        let id = s["id"].as_str().unwrap_or_default();
        let unsupported = s["support"] == "unsupported";
        let verdict = match results.get(id) {
            Some(_) if unsupported => {
                return Err(format!("{id} is unsupported but has a result"));
            }
            Some(v) => v.as_str(),
            None if unsupported => "unsupported",
            None => "untested",
        };
        *summary.entry(verdict).or_default() += 1;
        let gaps: Vec<Value> = s["kinds"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .flat_map(|kind| {
                UNPORTED
                    .iter()
                    .filter(move |(k, _)| *k == kind)
                    .map(|(k, what)| json!({"kind": k, "unchecked": what}))
            })
            .collect();
        let mut s = s.clone();
        s["verdict"] = json!(verdict);
        s["gaps"] = json!(gaps);
        if s.get("subresources").is_none() {
            s["subresources"] = json!([]);
        }
        scenarios.push(s);
    }
    if let Some(id) = results
        .keys()
        .find(|id| !scenarios.iter().any(|s| s["id"] == id.as_str()))
    {
        return Err(format!("result for unknown scenario {id}"));
    }
    let all_kinds: Vec<&str> = UNPORTED
        .iter()
        .filter(|(k, _)| *k == "*")
        .map(|(_, what)| *what)
        .collect();
    Ok(json!({
        "format": REPORT_FORMAT,
        "version": manifest["version"],
        "kubernetes": manifest["kubernetes"],
        "summary": summary,
        "gaps_all_kinds": all_kinds,
        "scenarios": scenarios,
    }))
}

/// The short human view of a [`report`].
pub fn render(report: &Value) -> String {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let list = |v: &Value| {
        v.as_array()
            .into_iter()
            .flatten()
            .map(s)
            .collect::<Vec<_>>()
    };
    let mut out = format!(
        "kubemu compatibility: scenarios v{}, Kubernetes {}\n",
        report["version"],
        s(&report["kubernetes"])
    );
    out += &VERDICTS
        .iter()
        .map(|v| format!("{} {v}", report["summary"][v]))
        .collect::<Vec<_>>()
        .join(", ");
    out += "\n\n";
    let mut rows = vec![[
        "VERDICT".to_string(),
        "SUPPORT".into(),
        "MODE".into(),
        "BASELINE".into(),
        "SCENARIO".into(),
    ]];
    let mut notes = Vec::new();
    // One line per kind: `Kind: gap; gap`.
    let mut by_kind = BTreeMap::<String, Vec<String>>::new();
    by_kind.insert("every kind".into(), list(&report["gaps_all_kinds"]));
    for sc in report["scenarios"].as_array().into_iter().flatten() {
        let requires = list(&sc["requires"]);
        let mode = if requires.is_empty() {
            s(&sc["executor"])
        } else {
            format!("{}: {}", s(&sc["executor"]), requires.join(", "))
        };
        rows.push([
            s(&sc["verdict"]),
            s(&sc["support"]),
            mode,
            s(&sc["baseline"]["type"]),
            s(&sc["id"]),
        ]);
        if sc.get("notes").is_some() {
            notes.push(format!("  {}: {}", s(&sc["id"]), s(&sc["notes"])));
        }
        for g in sc["gaps"].as_array().into_iter().flatten() {
            let what = by_kind.entry(s(&g["kind"])).or_default();
            if !what.contains(&s(&g["unchecked"])) {
                what.push(s(&g["unchecked"]));
            }
        }
    }
    let widths: Vec<usize> = (0..5)
        .map(|i| rows.iter().map(|r| r[i].len()).max().unwrap_or(0))
        .collect();
    for r in &rows {
        let line: Vec<String> = r
            .iter()
            .zip(&widths)
            .map(|(c, w)| format!("{c:w$}"))
            .collect();
        out += line.join("  ").trim_end();
        out += "\n";
    }
    if !notes.is_empty() {
        out += "\nNotes:\n";
        out += &notes.join("\n");
        out += "\n";
    }
    out += "\nAccepted without validation (kubemu_validation::validation::UNPORTED):\n";
    for (kind, what) in by_kind {
        out += &format!("  {kind}: {}\n", what.join("; "));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The scripts that write results, by the path the manifest names.
    const SCRIPTS: &[(&str, &str)] = &[
        (
            "scripts/cert-manager-check.sh",
            include_str!("../../../scripts/cert-manager-check.sh"),
        ),
        (
            "scripts/cloudnative-pg-check.sh",
            include_str!("../../../scripts/cloudnative-pg-check.sh"),
        ),
        (
            "scripts/kind-diff.sh",
            include_str!("../../../scripts/kind-diff.sh"),
        ),
        (
            "scripts/kubectl-smoke.sh",
            include_str!("../../../scripts/kubectl-smoke.sh"),
        ),
        (
            "scripts/popular-charts-check.sh",
            include_str!("../../../scripts/popular-charts-check.sh"),
        ),
        (
            "scripts/real-pod-check.sh",
            include_str!("../../../scripts/real-pod-check.sh"),
        ),
        (
            "scripts/reference-app-check.sh",
            include_str!("../../../scripts/reference-app-check.sh"),
        ),
        (
            "scripts/reference-app-chaos.sh",
            include_str!("../../../scripts/reference-app-chaos.sh"),
        ),
        (
            "scripts/reference-continuity.sh",
            include_str!("../../../scripts/reference-continuity.sh"),
        ),
    ];

    fn manifest() -> Value {
        serde_json::from_str(MANIFEST).unwrap()
    }

    /// Every scenario is well formed, and every supported one is
    /// started by name in the script it points at, so the list and the
    /// scripts cannot drift apart.
    #[test]
    fn manifest_matches_scripts() {
        let m = manifest();
        let version = include_str!("../../../crates/kubemu-api-types/openapi/VERSION");
        assert!(
            version.starts_with(&format!("v{}.", m["kubernetes"].as_str().unwrap())),
            "scenarios.json targets Kubernetes {}, the vendored API is {version}",
            m["kubernetes"]
        );
        let mut ids = Vec::new();
        for s in m["scenarios"].as_array().unwrap() {
            let id = s["id"].as_str().unwrap();
            assert!(!ids.contains(&id), "duplicate scenario {id}");
            ids.push(id);
            assert!(s["title"].is_string() && s["kinds"].is_array() && s["verbs"].is_array());
            assert!(
                matches!(s["executor"].as_str(), Some("sim" | "real")),
                "{id}"
            );
            for r in s["requires"].as_array().unwrap() {
                assert!(matches!(r.as_str(), Some("root" | "network")), "{id}: {r}");
            }
            assert!(s["baseline"]["type"].is_string(), "{id}");
            match s["support"].as_str() {
                Some("unsupported") => assert!(s.get("test").is_none(), "{id}"),
                Some("supported" | "partial") => {
                    let test = s["test"].as_str().unwrap();
                    assert!(s["run"].is_string(), "{id}");
                    let (_, text) = SCRIPTS
                        .iter()
                        .find(|(p, _)| *p == test)
                        .unwrap_or_else(|| panic!("{id}: unknown script {test}"));
                    assert!(
                        text.contains(&format!("compat_scenario {id}\n"))
                            || text.contains(&format!("scenario={id}\n")),
                        "{test} does not start scenario {id}"
                    );
                }
                other => panic!("{id}: support {other:?}"),
            }
        }
        // And every scenario a script starts is in the list.
        for (path, text) in SCRIPTS {
            for line in text.lines().map(str::trim) {
                let id = line
                    .strip_prefix("compat_scenario ")
                    .or_else(|| line.strip_prefix("scenario="));
                if let Some(id) = id.and_then(|i| i.split([';', ' ']).next()) {
                    assert!(
                        ids.contains(&id),
                        "{path} starts {id}, not in scenarios.json"
                    );
                }
            }
        }
    }

    #[test]
    fn verdicts_and_gaps() {
        let results = parse_results(
            "# from kind-diff\nconfigmap-reapply diverged\nservice-ip passed\nconfigmap-reapply passed\n",
        )
        .unwrap();
        let r = report(&results).unwrap();
        let get = |id: &str| {
            r["scenarios"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == id)
                .unwrap()
                .clone()
        };
        // The later line wins.
        assert_eq!(get("configmap-reapply")["verdict"], "passed");
        assert_eq!(get("service-ip")["verdict"], "passed");
        assert_eq!(get("watch-order")["verdict"], "untested");
        assert_eq!(get("custom-resources")["verdict"], "unsupported");
        let total = m_len();
        assert_eq!(r["summary"]["passed"], 2);
        assert_eq!(r["summary"]["diverged"], 0);
        assert_eq!(r["summary"]["unsupported"], 1);
        assert_eq!(r["summary"]["untested"], total - 3);
        // Gaps of the scenario's kinds only.
        let gaps = get("configmap-reapply")["gaps"].clone();
        assert!(
            gaps.as_array()
                .unwrap()
                .contains(&json!({"kind": "ConfigMap", "unchecked": "data key names and size"}))
        );
        assert!(!gaps.to_string().contains("\"Pod\""));
        assert!(r["gaps_all_kinds"].as_array().unwrap().len() >= 2);
        let text = render(&r);
        let row = text.lines().find(|l| l.ends_with(" service-ip")).unwrap();
        assert_eq!(
            row.split_whitespace().collect::<Vec<_>>(),
            ["passed", "supported", "sim", "kind", "service-ip"]
        );
        assert!(text.contains("\n  ConfigMap: data key names and size\n"));
        assert!(
            text.contains("\n  every kind: ownerReferences, finalizers and managedFields shape; ")
        );

        let diverged = parse_results("watch-order diverged").unwrap();
        assert_eq!(report(&diverged).unwrap()["summary"]["diverged"], 1);
    }

    fn m_len() -> usize {
        manifest()["scenarios"].as_array().unwrap().len()
    }

    #[test]
    fn rejects_unknown_and_malformed_results() {
        assert!(parse_results("service-ip ok").is_err());
        assert!(parse_results("service-ip").is_err());
        assert!(report(&parse_results("no-such-scenario passed").unwrap()).is_err());
        assert!(report(&parse_results("custom-resources passed").unwrap()).is_err());
    }
}
