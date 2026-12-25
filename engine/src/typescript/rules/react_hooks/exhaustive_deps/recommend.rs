//! `collectRecommendations` and the report on a dependency list that misses, repeats or over-declares values, with
//! the hint the plugin adds for refs, outer values, `props`, callbacks from props and `setState` calls.
use super::gather::Hook;
use super::{Call, Lint, Thrown};
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;

#[derive(Default)]
struct Tree {
    used: bool,
    satisfied: bool,
    subtree_used: bool,
    children: Vec<(String, usize)>,
}

fn at_path(trees: &mut Vec<Tree>, path: &str) -> usize {
    let mut node = 0;
    for key in path.split('.') {
        node = match trees[node].children.iter().find(|(name, _)| name == key) {
            Some((_, child)) => *child,
            None => {
                trees.push(Tree::default());
                let child = trees.len() - 1;
                trees[node].children.push((key.to_string(), child));
                child
            }
        };
    }
    node
}

fn insert(set: &mut Vec<String>, key: &str) {
    if !set.iter().any(|found| found == key) {
        set.push(key.to_string());
    }
}

fn scan(trees: &[Tree], node: usize, prefix: Option<&str>, missing: &mut Vec<String>, satisfying: &mut Vec<String>) {
    for (key, child) in &trees[node].children {
        let path = prefix.map_or_else(|| key.clone(), |prefix| format!("{prefix}.{key}"));
        let found = &trees[*child];
        if found.satisfied {
            if found.subtree_used {
                insert(satisfying, &path);
            }
        } else if found.used {
            insert(missing, &path);
        } else {
            scan(trees, *child, Some(&path), missing, satisfying);
        }
    }
}

pub struct Recommendations {
    pub suggested: Vec<String>,
    pub unnecessary: Vec<String>,
    pub duplicate: Vec<String>,
    pub missing: Vec<String>,
}

/// `collectRecommendations`.
pub fn collect(hook: &Hook, declared: &[String], external: &[String], effect: bool) -> Recommendations {
    let mut trees = vec![Tree::default()];
    for (key, _) in &hook.dependencies {
        let node = at_path(&mut trees, key);
        trees[node].used = true;
        let mut parent = 0;
        for name in key.split('.') {
            let Some((_, child)) = trees[parent].children.iter().find(|(found, _)| found == name).cloned() else {
                break;
            };
            trees[child].subtree_used = true;
            parent = child;
        }
    }
    for key in declared.iter().chain(&hook.stable) {
        let node = at_path(&mut trees, key);
        trees[node].satisfied = true;
    }
    let (mut missing, mut satisfying) = (Vec::new(), Vec::new());
    scan(&trees, 0, None, &mut missing, &mut satisfying);
    let (mut suggested, mut unnecessary, mut duplicate) = (Vec::new(), Vec::new(), Vec::new());
    for key in declared {
        if satisfying.contains(key) {
            if suggested.contains(key) {
                insert(&mut duplicate, key);
            } else {
                suggested.push(key.clone());
            }
        } else if effect && !key.ends_with(".current") && !external.contains(key) {
            insert(&mut suggested, key);
        } else {
            insert(&mut unnecessary, key);
        }
    }
    suggested.extend(missing.iter().cloned());
    Recommendations {
        suggested,
        unnecessary,
        duplicate,
        missing,
    }
}

/// `Array.prototype.sort` on strings: by UTF-16 code units.
pub fn js_sort(keys: &mut [String]) {
    keys.sort_by(|left, right| left.encode_utf16().cmp(right.encode_utf16()));
}

fn join_english(items: &[String]) -> String {
    let mut joined = String::new();
    for (at, item) in items.iter().enumerate() {
        joined.push_str(item);
        if at == 0 && items.len() == 2 {
            joined.push_str(" and ");
        } else if items.len() > 2 && at == items.len() - 2 {
            joined.push_str(", and ");
        } else if at + 1 < items.len() {
            joined.push_str(", ");
        }
    }
    joined
}

fn format(hook: &Hook, path: &str) -> String {
    let members: Vec<&str> = path.split('.').collect();
    let mut formatted = String::new();
    for (at, member) in members.iter().enumerate() {
        if at != 0 {
            let so_far = members[..=at].join(".");
            formatted.push_str(if hook.optional_chains.get(&so_far) == Some(&true) {
                "?."
            } else {
                "."
            });
        }
        formatted.push_str(member);
    }
    formatted
}

fn warning(hook: &Hook, deps: &[String], prefix: &str, label: &str, verb: &str) -> Option<String> {
    if deps.is_empty() {
        return None;
    }
    let mut sorted = deps.to_vec();
    js_sort(&mut sorted);
    let names: Vec<String> = sorted.iter().map(|name| format!("'{}'", format(hook, name))).collect();
    let many = deps.len() > 1;
    let head = if many { String::new() } else { format!("{prefix} ") };
    let noun = if many { "dependencies" } else { "dependency" };
    Some(format!(
        "{head}{label} {noun}: {}. Either {verb} {} or remove the dependency array.",
        join_english(&names),
        if many { "them" } else { "it" }
    ))
}

impl<'s> Lint<'_, '_, 's> {
    pub fn check_declared(&mut self, hook: &Hook<'s>, call: &Call<'s>, declared: Node<'s>) -> Result<(), Thrown> {
        let (keyed, external) = self.declared_keys(hook, call, declared)?;
        let keys: Vec<String> = keyed.iter().map(|(key, _)| key.clone()).collect();
        let found = collect(hook, &keys, &external, call.effect);
        if found.duplicate.len() + found.missing.len() + found.unnecessary.len() == 0 {
            self.constructions(hook, call, &keyed, declared);
            return Ok(());
        }
        let mut suggested = found.suggested.clone();
        if !call.effect && !found.missing.is_empty() {
            suggested = collect(hook, &[], &external, call.effect).suggested;
        }
        let mut sorted = keys.clone();
        js_sort(&mut sorted);
        if sorted.join(",") == keys.join(",") {
            js_sort(&mut suggested);
        }
        let extra = self.extra_warning(hook, call, &found, &external);
        let hook_text = self.text(call.hook);
        let problem = warning(hook, &found.missing, "a", "missing", "include")
            .or_else(|| warning(hook, &found.unnecessary, "an", "unnecessary", "exclude"))
            .or_else(|| warning(hook, &found.duplicate, "a", "duplicate", "omit"))
            .unwrap_or_default();
        let Some(extra) = extra else { return Ok(()) };
        let list = suggested
            .iter()
            .map(|key| format(hook, key))
            .collect::<Vec<_>>()
            .join(", ");
        let edit = Edit::replace(declared.start(), declared.end(), format!("[{list}]"));
        self.suggest(
            declared,
            format!("React Hook {hook_text} has {problem}{extra}"),
            format!("Update the dependencies array to be: [{list}]"),
            vec![edit],
        );
        Ok(())
    }

    /// The hint after the list of dependencies; `None` where the plugin returns without a report.
    fn extra_warning(
        &self,
        hook: &Hook<'s>,
        call: &Call<'s>,
        found: &Recommendations,
        external: &[String],
    ) -> Option<String> {
        if !found.unnecessary.is_empty() {
            if let Some(bad) = found.unnecessary.iter().find(|key| key.ends_with(".current")) {
                return Some(format!(
                    " Mutable values like '{bad}' aren't valid dependencies because mutating them doesn't re-render the component."
                ));
            }
            if let Some(dep) = external
                .first()
                .filter(|dep| self.variables.in_scope(hook.scope, dep).is_none())
            {
                return Some(format!(
                    " Outer scope values like '{dep}' aren't valid dependencies because mutating them doesn't re-render the component."
                ));
            }
        }
        if found.missing.iter().any(|key| key == "props") {
            let props = hook.dependency("props")?;
            let in_members = props.references.iter().all(|(reference, _)| {
                let parent = reference.identifier.parent();
                parent.is_some_and(|parent| parent.is("MemberExpression") || parent.is("OptionalMemberExpression"))
            });
            if in_members {
                let hook_text = self.text(call.hook);
                return Some(format!(
                    " However, 'props' will change when *any* prop changes, so the preferred fix is to destructure the 'props' object outside of the {} call and refer to those specific props inside {hook_text}.",
                    call.name
                ));
            }
        }
        if let Some(callback) = found
            .missing
            .iter()
            .find(|missing| self.callback_from_props(hook, missing))
        {
            return Some(format!(
                " If '{callback}' changes too often, find the parent component that defines it and wrap that definition in useCallback."
            ));
        }
        Some(self.set_state_hint(hook, &found.missing).unwrap_or_default())
    }

    fn callback_from_props(&self, hook: &Hook<'s>, missing: &str) -> bool {
        let top = self.variables.in_scope(hook.pure.component, missing);
        let Some(used) = hook.dependency(missing) else {
            return false;
        };
        let Some(top) = top.filter(|top| used.references.first().map(|(_, key)| key) == Some(top)) else {
            return false;
        };
        let var = self.variables.var(top);
        if var.defs.first().is_none_or(|def| def.kind != DefKind::Parameter) {
            return false;
        }
        used.references.iter().any(|(reference, _)| {
            let parent = reference.identifier.parent();
            parent.is_some_and(|parent| {
                (parent.is("CallExpression") || parent.is("OptionalCallExpression"))
                    && parent.node("callee") == Some(reference.identifier)
            })
        })
    }

    fn set_state_hint(&self, hook: &Hook<'s>, missing: &[String]) -> Option<String> {
        for name in missing {
            let Some(used) = hook.dependency(name) else { continue };
            for (reference, key) in &used.references {
                let identifier = reference.identifier;
                let mut maybe = identifier.parent();
                while let Some(call) = maybe.filter(|call| *call != hook.pure.component.block) {
                    let callee = call.node("callee").filter(|_| call.is("CallExpression"));
                    let state =
                        callee.and_then(|callee| self.known.set_state_sites.get(&callee.index).copied().flatten());
                    if let (Some(callee), Some(state)) = (callee, state) {
                        let setter = callee.name().unwrap_or_default();
                        if state.name().is_some_and(|state| state == *name) {
                            let first: String = name.chars().take(1).collect();
                            return Some(format!(
                                " You can also do a functional update '{setter}({first} => ...)' if you only need '{name}' in the '{setter}' call."
                            ));
                        }
                        if self.known.state_variables.contains(&identifier.index) {
                            return Some(format!(
                                " You can also replace multiple useState variables with useReducer if '{setter}' needs the current value of '{name}'."
                            ));
                        }
                        if self
                            .variables
                            .var(*key)
                            .defs
                            .first()
                            .is_some_and(|def| def.kind == DefKind::Parameter)
                        {
                            return Some(format!(
                                " If '{setter}' needs the current value of '{name}', you can also switch to useReducer instead of useState and read '{name}' in the reducer."
                            ));
                        }
                        break;
                    }
                    maybe = call.parent();
                }
            }
        }
        None
    }
}
