//! `react-hooks/exhaustive-deps` of `eslint-plugin-react-hooks` 7.1.1 (`ExhaustiveDeps.ts`) with no options: the
//! dependency lists of `useEffect`, `useLayoutEffect`, `useCallback`, `useMemo` and `useImperativeHandle`, against
//! the values their callbacks read, on the scopes typescript-eslint's scope manager builds.
mod declared;
mod gather;
mod recommend;
mod stable;
mod variables;

use super::scopes::Tree;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::view::Node;
use stable::Known;
use variables::Variables;

pub const RULE: &str = "react-hooks/exhaustive-deps";

/// One report: its range, its message and its suggestions, each a description and its edits.
pub struct Report {
    pub start: u32,
    pub end: u32,
    pub message: String,
    pub suggest: Vec<(String, Vec<Edit>)>,
}

/// Where the plugin would throw: `analyzePropertyChain` on a node it does not know (`Unsupported`), or a property
/// read of something missing (`Crash`).
#[derive(Debug, PartialEq)]
pub enum Thrown {
    Unsupported,
    Crash,
}

pub struct Lint<'r, 'a, 's> {
    pub context: &'r Context<'a, 's>,
    pub variables: Variables<'r, 'a, 's>,
    pub known: Known<'s>,
    pub reports: Vec<Report>,
}

impl<'s> Lint<'_, '_, 's> {
    pub fn text(&self, node: Node) -> &'s str {
        self.context.file.slice(node.start(), node.end())
    }

    pub fn report(&mut self, node: Node, message: String) {
        self.reports.push(Report {
            start: node.start(),
            end: node.end(),
            message,
            suggest: Vec::new(),
        });
    }

    pub fn suggest(&mut self, node: Node, message: String, desc: String, edits: Vec<Edit>) {
        self.reports.push(Report {
            start: node.start(),
            end: node.end(),
            message,
            suggest: vec![(desc, edits)],
        });
    }
}

/// `getNodeWithoutReactNamespace`.
pub fn without_react(node: Node) -> Node {
    let react = node.is("MemberExpression")
        && node
            .node("object")
            .is_some_and(|object| object.is("Identifier") && object.name().as_deref() == Some("React"));
    match node.node("property") {
        Some(property) if react && property.is("Identifier") && !node.flag("computed") => property,
        _ => node,
    }
}

fn callback_index(callee: Node) -> Option<usize> {
    let node = without_react(callee);
    if !node.is("Identifier") {
        return None;
    }
    match node.name().as_deref()? {
        "useEffect" | "useLayoutEffect" | "useCallback" | "useMemo" => Some(0),
        "useImperativeHandle" => Some(1),
        _ => None,
    }
}

/// `/Effect($|[^a-z])/`.
fn is_effect(name: &str) -> bool {
    name.match_indices("Effect").any(|(at, _)| {
        name[at + 6..]
            .chars()
            .next()
            .is_none_or(|next| !next.is_ascii_lowercase())
    })
}

fn unknown(name: &str) -> String {
    format!("React Hook {name} received a function whose dependencies are unknown. Pass an inline function instead.")
}

pub struct Call<'s> {
    pub hook: Node<'s>,
    pub name: String,
    pub declared: Option<Node<'s>>,
    pub effect: bool,
}

impl<'s> Lint<'_, '_, 's> {
    /// `visitCallExpression`.
    fn visit(&mut self, node: Node<'s>) -> Result<(), Thrown> {
        let Some(hook) = node.node("callee") else { return Ok(()) };
        let Some(index) = callback_index(hook) else {
            return Ok(());
        };
        let arguments = node.list("arguments");
        let name = without_react(hook)
            .name()
            .map(|name| name.to_string())
            .unwrap_or_default();
        let maybe = arguments.get(index + 1).copied().flatten();
        let declared = maybe.filter(|node| !(node.is("Identifier") && node.name().as_deref() == Some("undefined")));
        let effect = is_effect(&name);
        let Some(mut callback) = arguments.get(index).copied().flatten() else {
            self.report(
                hook,
                format!(
                    "React Hook {name} requires an effect callback. Did you forget to pass a callback to the hook?"
                ),
            );
            return Ok(());
        };
        if declared.is_none() && !effect {
            if name == "useMemo" || name == "useCallback" {
                self.report(hook, format!("React Hook {name} does nothing when called with only one argument. Did you forget to pass an array of dependencies?"));
            }
            return Ok(());
        }
        while callback.is("TSAsExpression") || callback.is("AsExpression") {
            callback = callback.node("expression").ok_or(Thrown::Crash)?;
        }
        let call = Call {
            hook,
            name,
            declared,
            effect,
        };
        match callback.kind() {
            "FunctionExpression" | "ArrowFunctionExpression" => return self.visit_function(callback, &call),
            "Identifier" => {
                let Some(declared) = declared else { return Ok(()) };
                let named = callback.name().unwrap_or_default();
                let listed = declared
                    .list("elements")
                    .into_iter()
                    .flatten()
                    .any(|element| element.is("Identifier") && element.name() == Some(named.clone()));
                if listed {
                    return Ok(());
                }
                let scope = self.variables.tree.scope_of(callback);
                let Some(key) = self.variables.in_scope(scope, &named) else {
                    return Ok(());
                };
                let var = self.variables.var(key);
                if let Some(def) = var.defs.first() {
                    use crate::typescript::rules::support::scope::DefKind;
                    if def.kind == DefKind::Parameter {
                        self.report(hook, unknown(&call.name));
                        return Ok(());
                    }
                    if matches!(def.kind, DefKind::Variable | DefKind::FunctionName) {
                        if def.node.is("FunctionDeclaration") {
                            return self.visit_function(def.node, &call);
                        }
                        let init = def.node.node("init").filter(|_| def.node.is("VariableDeclarator"));
                        if let Some(init) =
                            init.filter(|init| init.is("ArrowFunctionExpression") || init.is("FunctionExpression"))
                        {
                            return self.visit_function(init, &call);
                        }
                    }
                }
                let message = format!(
                    "React Hook {} has a missing dependency: '{named}'. Either include it or remove the dependency array.",
                    call.name
                );
                let edit = Edit::replace(declared.start(), declared.end(), format!("[{named}]"));
                self.suggest(
                    hook,
                    message,
                    format!("Update the dependencies array to be: [{named}]"),
                    vec![edit],
                );
            }
            _ => self.report(hook, unknown(&call.name)),
        }
        Ok(())
    }
}

/// The reports, or `None` where the plugin would throw and ESLint would answer for the file.
pub fn reports(context: &Context, tree: Tree) -> Option<Vec<Report>> {
    let (view, scopes) = context.estree?;
    let variables = Variables::new(scopes, tree, view);
    let mut lint = Lint {
        context,
        variables,
        known: Known::default(),
        reports: Vec::new(),
    };
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        lint.visit(node).ok()?;
    }
    Some(lint.reports)
}
