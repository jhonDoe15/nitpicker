//! The features of a TypeScript project, below `main` in each of its source roots unless the project says otherwise.
use super::FeatureLayout;
use crate::typescript::runner::layout::Layout;
use crate::typescript::runner::policy::Policy;
use serde_json::Value;

const FEATURES: &str = "main/features";
const SHARED: &str = "main/shared";

fn below_each(layout: &Layout, folder: &str) -> Vec<String> {
    let glob = |root: &String| match root.as_str() {
        "." => format!("**/{folder}"),
        root => format!("**/{root}/{folder}"),
    };
    layout.source_roots.iter().map(glob).collect()
}

pub fn layout_of(policy: &Policy, layout: &Layout) -> Result<FeatureLayout, String> {
    let named = policy.at(&["layout"]);
    let roots = |key: &str| match &named[key] {
        Value::Null => Ok(None),
        roots => serde_json::from_value::<Vec<String>>(roots.clone())
            .map(Some)
            .map_err(|problem| format!("the layout has an unexpected value: {problem}")),
    };
    let shared = roots("sharedRoots")?;
    Ok(FeatureLayout {
        shared_inside_features: Some(shared.is_some()),
        shared_roots: shared.or_else(|| Some(below_each(layout, SHARED))),
        feature_roots: roots("featureRoots")?.or_else(|| Some(below_each(layout, FEATURES))),
        ..FeatureLayout::default()
    })
}
