//! The (file, rule) pairs an engine report leaves to the tool it replaces: its hand-backs with the reason
//! `not-answered`, the files relative to the folder `prefix` names.
use std::collections::BTreeSet;

pub fn handed_back(report: &serde_json::Value, prefix: &str) -> BTreeSet<(String, String)> {
    let hand_backs = report["handBacks"].as_array().expect("hand-backs");
    hand_backs
        .iter()
        .filter(|handed| handed["reason"] == "not-answered")
        .flat_map(|handed| {
            let file = handed["file"].as_str().expect("file");
            let file = file.strip_prefix(prefix).unwrap_or(file).to_string();
            let rules = handed["rules"].as_array().expect("rules").iter();
            rules.map(move |rule| (file.clone(), rule.as_str().expect("rule").to_string()))
        })
        .collect()
}
