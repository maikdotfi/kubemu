//! `kubemu report` (ADR 0035): every cluster the running `kubemu up` has
//! served, live or down, joined with a test runner's JUnit by cluster
//! name, as JSON, as the runner's JUnit annotated with each case's
//! cluster and faults, and as a short summary.

use std::collections::BTreeMap;

use quick_xml::events::{BytesStart, Event};
use serde_json::{Value, json};

pub const USAGE: &str = "usage: kubemu report [--junit FILE] [--map CASE=CLUSTER]... [--json OUT] [--junit-out OUT] [--reset] [--host HOST] [--server-port PORT]\n  Asks the running `kubemu up` (default 127.0.0.1:6443) for every cluster it has served, live or taken down, each with its parent snapshot, schedule seed and hash, the faults that fired, kubemu's warning Events, its peak pod count and the process's RSS sampled while it ran (ADR 0035).\n  --junit joins a test runner's JUnit: each test case gets the cluster named after it, the case's name as is or lowercased with every run of other characters than a-z and 0-9 turned into one -, so a fork per scenario named that way joins by itself; --map CASE=CLUSTER names another.\n  Writes the JSON to OUT (default kubemu-report.json) and the JUnit to OUT (default kubemu-report.xml): the input unchanged apart from a <properties> block per case (kubemu.cluster, kubemu.seed, kubemu.schedule, kubemu.faults, kubemu.warnings) and the case's fault log appended to its <system-out>; without --junit, one passed case per cluster. Prints a summary, failures first.\n  --reset then forgets the clusters already down, so a long suite keeps the process's memory bounded; live clusters stay.";

/// A test case of the runner's JUnit.
#[derive(Debug, Default)]
struct Case {
    name: String,
    classname: String,
    suite: String,
    time: Option<f64>,
    /// passed, failed, error or skipped.
    status: &'static str,
    message: String,
}

/// The cluster a case is named after: `--map`, its name, or its slug.
fn cluster_for(
    name: &str,
    map: &BTreeMap<String, String>,
    clusters: &BTreeMap<String, Value>,
) -> Option<String> {
    if let Some(c) = map.get(name) {
        return Some(c.clone());
    }
    [name.to_owned(), slug(name)]
        .into_iter()
        .find(|c| clusters.contains_key(c))
}

/// `Database unavailable (issue #7)` → `database-unavailable-issue-7`.
pub fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_lowercase());
        } else if !s.is_empty() && !s.ends_with('-') {
            s.push('-');
        }
    }
    s.trim_end_matches('-').to_owned()
}

fn attr(e: &BytesStart<'_>, k: &str) -> String {
    e.try_get_attribute(k)
        .ok()
        .flatten()
        .and_then(|a| {
            a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .ok()
                .map(|v| v.into_owned())
        })
        .unwrap_or_default()
}

/// A fault as a line of the summary and of `<system-out>`.
fn fault_line(f: &Value) -> String {
    format!(
        "+{}ms {} {} #{} {} ({})",
        f["offsetMs"],
        f["point"].as_str().unwrap_or(""),
        f["target"].as_str().unwrap_or(""),
        f["n"],
        f["fault"].as_str().unwrap_or(""),
        f["source"].as_str().unwrap_or(""),
    )
}

/// The faults grouped by point, target and kind (the fault without its
/// drawn parameters), in order of first appearance, with counts.
fn fault_groups(c: &Value) -> Vec<String> {
    let mut groups: Vec<(String, usize)> = Vec::new();
    for f in c["faults"].as_array().into_iter().flatten() {
        let kind: Vec<&str> = f["fault"]
            .as_str()
            .unwrap_or("")
            .split(' ')
            .filter(|w| !w.contains('='))
            .collect();
        let key = format!(
            "{} {} {}",
            f["point"].as_str().unwrap_or(""),
            f["target"].as_str().unwrap_or(""),
            kind.join(" ")
        );
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, n)) => *n += 1,
            None => groups.push((key, 1)),
        }
    }
    groups
        .into_iter()
        .map(|(k, n)| format!("{k} x{n}"))
        .collect()
}

/// One line naming the cluster, its schedule and what fired.
fn headline(c: &Value) -> String {
    let mut s = format!("cluster {}", c["name"].as_str().unwrap_or(""));
    if let Some(snap) = c["snapshot"].as_str() {
        s += &format!(" (fork of {snap})");
    }
    match c["seed"].as_u64() {
        Some(seed) => {
            s += &format!(
                ", schedule seed {seed} hash {}",
                c["scheduleHash"].as_str().unwrap_or("")
            )
        }
        None => s += ", no schedule",
    }
    let n = |k: &str| c[k].as_array().map_or(0, Vec::len);
    s + &format!(", {} faults, {} warnings", n("faults"), n("warnings"))
}

/// What a case's `<system-out>` gets: the headline, the fault log and the
/// warnings.
fn system_out(c: &Value) -> String {
    let mut s = format!("\nkubemu: {}\n", headline(c));
    for f in c["faults"].as_array().into_iter().flatten() {
        s += &format!("kubemu: fault {}\n", fault_line(f));
    }
    for w in c["warnings"].as_array().into_iter().flatten() {
        s += &format!(
            "kubemu: warning {} {} x{}: {}\n",
            w["reason"].as_str().unwrap_or(""),
            w["object"].as_str().unwrap_or(""),
            w["count"],
            w["message"].as_str().unwrap_or("")
        );
    }
    s
}

fn properties(c: &Value) -> String {
    let n = |k: &str| c[k].as_array().map_or(0, Vec::len).to_string();
    let props = [
        (
            "kubemu.cluster",
            c["name"].as_str().unwrap_or("").to_owned(),
        ),
        (
            "kubemu.seed",
            c["seed"]
                .as_u64()
                .map_or_else(String::new, |s| s.to_string()),
        ),
        (
            "kubemu.schedule",
            c["scheduleHash"].as_str().unwrap_or("").to_owned(),
        ),
        ("kubemu.faults", n("faults")),
        ("kubemu.warnings", n("warnings")),
    ];
    let mut s = String::from("<properties>");
    for (k, v) in props {
        s += &format!(
            "<property name=\"{k}\" value=\"{}\"/>",
            quick_xml::escape::escape(&v)
        );
    }
    s + "</properties>"
}

/// Reads the runner's JUnit and annotates it: per case the edits
/// (byte range replaced, text) that add the cluster's data.
fn annotate(
    xml: &str,
    map: &BTreeMap<String, String>,
    clusters: &BTreeMap<String, Value>,
) -> Result<(Vec<Case>, String), String> {
    let mut r = quick_xml::Reader::from_str(xml);
    r.config_mut().trim_text(false);
    let mut cases = Vec::new();
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let mut suites: Vec<String> = Vec::new();
    // The open case: its index and cluster, and whether it had a <system-out>.
    let mut open: Option<(usize, Option<String>, bool)> = None;
    let mut depth_in_case = 0usize;
    loop {
        let before = r.buffer_position() as usize;
        let ev = r
            .read_event()
            .map_err(|e| format!("not JUnit XML at byte {before}: {e}"))?;
        let after = r.buffer_position() as usize;
        let start_case = |e: &BytesStart<'_>, suites: &[String]| Case {
            name: attr(e, "name"),
            classname: attr(e, "classname"),
            suite: suites.last().cloned().unwrap_or_default(),
            time: attr(e, "time").parse().ok(),
            status: "passed",
            message: String::new(),
        };
        match ev {
            Event::Eof => break,
            Event::Start(e) if e.local_name().as_ref() == "testsuite" => {
                suites.push(attr(&e, "name"))
            }
            Event::End(e) if e.local_name().as_ref() == "testsuite" => {
                suites.pop();
            }
            Event::Start(e) if open.is_none() && e.local_name().as_ref() == "testcase" => {
                let case = start_case(&e, &suites);
                let cluster = cluster_for(&case.name, map, clusters);
                if let Some(c) = cluster.as_ref().and_then(|c| clusters.get(c)) {
                    edits.push((after, after, properties(c)));
                }
                cases.push(case);
                open = Some((cases.len() - 1, cluster, false));
                depth_in_case = 0;
            }
            Event::Empty(e) if open.is_none() && e.local_name().as_ref() == "testcase" => {
                let case = start_case(&e, &suites);
                if let Some(c) = cluster_for(&case.name, map, clusters)
                    .as_ref()
                    .and_then(|c| clusters.get(c))
                {
                    // `<testcase .../>` opens and closes around the data.
                    edits.push((
                        after - 2,
                        after,
                        format!(
                            ">{}<system-out>{}</system-out></testcase>",
                            properties(c),
                            quick_xml::escape::escape(system_out(c))
                        ),
                    ));
                }
                cases.push(case);
            }
            Event::Start(ref e) | Event::Empty(ref e) if open.is_some() => {
                let status = match e.local_name().as_ref() {
                    "failure" => Some("failed"),
                    "error" => Some("error"),
                    "skipped" => Some("skipped"),
                    _ => None,
                };
                let (i, _, _) = open.as_ref().expect("checked");
                if let Some(s) = status
                    && depth_in_case == 0
                {
                    cases[*i].status = s;
                    cases[*i].message = attr(e, "message");
                }
                if matches!(ev, Event::Start(_)) {
                    depth_in_case += 1;
                }
            }
            Event::End(e) if open.is_some() => {
                let name = e.local_name();
                let name = name.as_ref();
                if name == "testcase" && depth_in_case == 0 {
                    let (_, cluster, had_out) = open.take().expect("checked");
                    if !had_out && let Some(c) = cluster.as_ref().and_then(|c| clusters.get(c)) {
                        edits.push((
                            before,
                            before,
                            format!(
                                "<system-out>{}</system-out>",
                                quick_xml::escape::escape(system_out(c))
                            ),
                        ));
                    }
                } else {
                    depth_in_case = depth_in_case.saturating_sub(1);
                    if name == "system-out" && depth_in_case == 0 {
                        let (_, cluster, had_out) = open.as_mut().expect("checked");
                        if !*had_out && let Some(c) = cluster.as_ref().and_then(|c| clusters.get(c))
                        {
                            edits.push((
                                before,
                                before,
                                quick_xml::escape::escape(system_out(c)).into_owned(),
                            ));
                        }
                        *had_out = true;
                    }
                }
            }
            _ => {}
        }
    }
    let mut out = String::with_capacity(xml.len() + edits.len() * 512);
    let mut at = 0;
    for (from, to, text) in edits {
        out.push_str(&xml[at..from]);
        out.push_str(&text);
        at = to;
    }
    out.push_str(&xml[at..]);
    Ok((cases, out))
}

/// The JUnit without a runner's: one passed case per cluster.
fn junit_of_clusters(clusters: &BTreeMap<String, Value>) -> String {
    let mut s = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites name=\"kubemu\">\n  <testsuite name=\"kubemu\" tests=\"{}\" failures=\"0\" errors=\"0\">\n",
        clusters.len()
    );
    for (name, c) in clusters {
        s += &format!(
            "    <testcase name=\"{}\" classname=\"kubemu\">{}<system-out>{}</system-out></testcase>\n",
            quick_xml::escape::escape(name),
            properties(c),
            quick_xml::escape::escape(system_out(c))
        );
    }
    s + "  </testsuite>\n</testsuites>\n"
}

/// `kubemu report`: the report of `data` (the control API's), joined
/// with the JUnit text `junit`. Returns the JSON, the JUnit and the
/// summary.
pub fn render(
    data: &Value,
    junit: Option<&str>,
    map: &BTreeMap<String, String>,
) -> Result<(Value, String, String), String> {
    let clusters: BTreeMap<String, Value> = data["clusters"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| Some((c["name"].as_str()?.to_owned(), c.clone())))
        .collect();
    let (cases, xml) = match junit {
        Some(x) => annotate(x, map, &clusters)?,
        None => (Vec::new(), junit_of_clusters(&clusters)),
    };
    let mut json = data.clone();
    let joined: Vec<(Case, Option<String>)> = cases
        .into_iter()
        .map(|c| {
            let cl = cluster_for(&c.name, map, &clusters).filter(|n| clusters.contains_key(n));
            (c, cl)
        })
        .collect();
    json["testCases"] = joined
        .iter()
        .map(|(c, cl)| {
            json!({
                "name": c.name,
                "classname": c.classname,
                "suite": c.suite,
                "status": c.status,
                "message": c.message,
                "timeSeconds": c.time,
                "cluster": cl,
            })
        })
        .collect();
    let mut summary = String::new();
    let failing = |s: &str| s == "failed" || s == "error";
    let mut order: Vec<&(Case, Option<String>)> = joined.iter().collect();
    order.sort_by_key(|(c, _)| !failing(c.status));
    for (c, cl) in &order {
        let status = if failing(c.status) {
            c.status.to_uppercase()
        } else {
            c.status.to_owned()
        };
        summary += &format!("{status:<8} {}", c.name);
        match cl.as_ref().and_then(|n| clusters.get(n)) {
            Some(cd) => {
                summary += &format!(": {}\n", headline(cd));
                for g in fault_groups(cd) {
                    summary += &format!("           {g}\n");
                }
            }
            None => {
                summary += &format!(
                    ": no cluster named {:?} or {:?} (--map CASE=CLUSTER names one)\n",
                    c.name,
                    slug(&c.name)
                )
            }
        }
        if failing(c.status) && !c.message.is_empty() {
            summary += &format!("           {}: {}\n", c.status, c.message);
        }
    }
    let used: std::collections::BTreeSet<&String> =
        joined.iter().filter_map(|(_, c)| c.as_ref()).collect();
    let rest: Vec<&Value> = clusters
        .iter()
        .filter(|(n, _)| !used.contains(n))
        .map(|(_, c)| c)
        .collect();
    if junit.is_some() && !rest.is_empty() {
        summary += "clusters without a test case:\n";
    }
    for c in &rest {
        summary += &format!("  {}\n", headline(c));
        for g in fault_groups(c) {
            summary += &format!("           {g}\n");
        }
    }
    let p = &data["process"];
    let mib = |v: &Value| {
        v.as_u64()
            .map_or_else(|| "?".into(), |b| (b >> 20).to_string())
    };
    summary += &format!(
        "{} test cases ({} failing), {} clusters, {} faults, {} warnings; kubemu up seed {}, RSS {} MiB (peak {} MiB)\n",
        joined.len(),
        joined.iter().filter(|(c, _)| failing(c.status)).count(),
        clusters.len(),
        p["faults"],
        p["warnings"],
        p["seed"],
        mib(&p["rssBytes"]),
        mib(&p["peakRssBytes"]),
    );
    Ok((json, xml, summary))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> Value {
        json!({
            "formatVersion": 1,
            "process": {"seed": 3, "faults": 2, "warnings": 1, "rssBytes": 1 << 21, "peakRssBytes": 1 << 22},
            "clusters": [
                {"name": "database-unavailable", "snapshot": "base", "seed": 7, "scheduleHash": "abc",
                 "faults": [
                    {"point": "pod", "target": "default/ref-db-0", "n": 0, "fault": "pod-kill", "source": "scripted[0]", "offsetMs": 2000},
                    {"point": "ingress", "target": "app.test", "n": 4, "fault": "latency delay=120ms", "source": "generator[1]", "offsetMs": 2500}],
                 "warnings": [{"reason": "BackOff", "object": "Pod default/x", "count": 2, "message": "a < b"}]},
                {"name": "other", "seed": null, "faults": [], "warnings": []},
                {"name": "kubemu", "faults": [], "warnings": []}
            ]
        })
    }

    #[test]
    fn joins_by_slug_and_map_and_keeps_the_rest_of_the_file() {
        let junit = r#"<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="godog">
  <testsuite name="Reference app" tests="3">
    <testcase name="Database unavailable" classname="x" time="1.5">
      <failure message="boom &amp; more"><![CDATA[trace]]></failure>
      <system-out>runner &lt;out&gt;</system-out>
    </testcase>
    <testcase name="Mapped one" classname="x"></testcase>
    <testcase name="Lonely" classname="x"/>
  </testsuite>
</testsuites>
"#;
        let map = BTreeMap::from([("Mapped one".to_owned(), "other".to_owned())]);
        let (json, xml, summary) = render(&data(), Some(junit), &map).unwrap();
        let cases = json["testCases"].as_array().unwrap();
        assert_eq!(cases[0]["cluster"], "database-unavailable");
        assert_eq!(cases[0]["status"], "failed");
        assert_eq!(cases[0]["message"], "boom & more");
        assert_eq!(cases[0]["suite"], "Reference app");
        assert_eq!(cases[1]["cluster"], "other");
        assert_eq!(cases[1]["status"], "passed");
        assert_eq!(cases[2]["cluster"], Value::Null);
        // Only insertions: removing them gives the input back.
        let stripped = xml
            .replace(&properties(&data()["clusters"][0]), "")
            .replace(&properties(&data()["clusters"][1]), "");
        let out0 = quick_xml::escape::escape(system_out(&data()["clusters"][0])).into_owned();
        let out1 = quick_xml::escape::escape(system_out(&data()["clusters"][1])).into_owned();
        let stripped = stripped
            .replace(&out0, "")
            .replace(&format!("<system-out>{out1}</system-out>"), "");
        assert_eq!(stripped, junit);
        // The fault log lands inside the runner's own system-out.
        assert!(xml.contains("runner &lt;out&gt;\nkubemu: cluster database-unavailable"));
        assert!(xml.contains("a &lt; b"));
        // Well-formed, with the properties where CI tools read them.
        let mut r = quick_xml::Reader::from_str(&xml);
        let mut props = 0;
        loop {
            match r.read_event().unwrap() {
                Event::Eof => break,
                Event::Empty(e) if e.local_name().as_ref() == "property" => props += 1,
                _ => {}
            }
        }
        assert_eq!(props, 10);
        // Failures first, faults grouped; the unused cluster listed.
        assert!(summary.starts_with("FAILED   Database unavailable: cluster database-unavailable (fork of base), schedule seed 7 hash abc, 2 faults, 1 warnings"));
        assert!(summary.contains("pod default/ref-db-0 pod-kill x1"));
        assert!(summary.contains("ingress app.test latency x1"));
        assert!(summary.contains("Lonely: no cluster named"));
        assert!(summary.contains("clusters without a test case:\n  cluster kubemu"));
    }

    #[test]
    fn without_junit_one_case_per_cluster() {
        let (json, xml, _) = render(&data(), None, &BTreeMap::new()).unwrap();
        assert_eq!(json["testCases"], json!([]));
        assert_eq!(xml.matches("<testcase ").count(), 3);
        assert!(xml.contains("<property name=\"kubemu.seed\" value=\"7\"/>"));
    }

    #[test]
    fn slugs() {
        assert_eq!(
            slug("Database unavailable (issue #7)"),
            "database-unavailable-issue-7"
        );
        assert_eq!(slug("  Flaky  ingress!"), "flaky-ingress");
        // Kept in step with kubemuhelper.ClusterName (testing/bdd).
        assert_eq!(slug("Ünïcode name"), "n-code-name");
    }
}
