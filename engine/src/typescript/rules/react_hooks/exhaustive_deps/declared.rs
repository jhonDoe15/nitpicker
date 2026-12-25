//! The declared dependency list of a hook call: the elements the plugin cannot check, the keys it reads from the
//! rest, and, when the list matches, the values declared in the component that change on every render
//! (`scanForConstructions`).
use super::gather::{Hook, chain};
use super::variables::Var;
use super::{Call, Lint, Thrown};
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::{Node, Value};

/// `getConstructionExpressionType`.
fn construction(node: Node) -> Option<&'static str> {
    let either = |left: &str, right: &str| construction(node.node(left)?).or_else(|| construction(node.node(right)?));
    let found = match node.kind() {
        "ObjectExpression" => "object",
        "ArrayExpression" => "array",
        "ArrowFunctionExpression" | "FunctionExpression" => "function",
        "ClassExpression" => "class",
        "ConditionalExpression" => {
            let consequent = node.node("consequent").and_then(construction);
            consequent
                .or_else(|| node.node("alternate").and_then(construction))
                .map(|_| "conditional")?
        }
        "LogicalExpression" => either("left", "right").map(|_| "logical expression")?,
        "JSXFragment" => "JSX fragment",
        "JSXElement" => "JSX element",
        "AssignmentExpression" => node
            .node("right")
            .and_then(construction)
            .map(|_| "assignment expression")?,
        "NewExpression" => "object construction",
        "Literal" if node.node("regex").is_some() && !node.is_null_value() => "regular expression",
        "TypeCastExpression" | "AsExpression" | "TSAsExpression" => construction(node.node("expression")?)?,
        _ => return None,
    };
    Some(found)
}

impl<'s> Lint<'_, '_, 's> {
    fn literal(&mut self, hook: &Hook<'s>, element: Node<'s>) {
        let raw = self.text(element);
        let value = match element.get("value") {
            Value::Text(..) => element
                .text("value")
                .map(|value| value.to_string())
                .filter(|value| !value.is_empty()),
            _ => None,
        };
        let message = match value.filter(|value| hook.dependency(value).is_some()) {
            Some(value) => format!(
                "The {raw} literal is not a valid dependency because it never changes. Did you mean to include {value} in the array instead?"
            ),
            None => format!(
                "The {raw} literal is not a valid dependency because it never changes. You can safely remove it."
            ),
        };
        self.report(element, message);
    }

    /// The declared keys with their nodes, and the keys of values declared outside the component; `None` when the
    /// list is not an array literal.
    pub fn declared_keys(
        &mut self,
        hook: &Hook<'s>,
        call: &Call<'s>,
        declared: Node<'s>,
    ) -> Result<(Vec<(String, Node<'s>)>, Vec<String>), Thrown> {
        let hook_text = self.text(call.hook);
        let array = match declared.kind() {
            "ArrayExpression" => Some(declared),
            "TSAsExpression" => declared
                .node("expression")
                .filter(|expression| expression.is("ArrayExpression")),
            _ => None,
        };
        let Some(array) = array else {
            let message = format!(
                "React Hook {hook_text} was passed a dependency list that is not an array literal. This means we can't statically verify whether you've passed the correct dependencies."
            );
            self.report(declared, message);
            return Ok((Vec::new(), Vec::new()));
        };
        let mut keys = Vec::new();
        let mut external: Vec<String> = Vec::new();
        for element in array.list("elements").into_iter().flatten() {
            if element.is("SpreadElement") {
                let message = format!(
                    "React Hook {hook_text} has a spread element in its dependency array. This means we can't statically verify whether you've passed the correct dependencies."
                );
                self.report(element, message);
                continue;
            }
            if self.known.effect_events.contains(&element.index) {
                let text = self.text(element);
                let message = format!(
                    "Functions returned from `useEffectEvent` must not be included in the dependency array. Remove `{text}` from the list."
                );
                self.suggest(
                    element,
                    message,
                    format!("Remove the dependency `{text}`"),
                    vec![Edit::remove(element.start(), element.end())],
                );
            }
            let key = match chain(element, None) {
                Ok(key) => key,
                Err(Thrown::Unsupported) if element.is("Literal") => {
                    self.literal(hook, element);
                    continue;
                }
                Err(Thrown::Unsupported) => {
                    let message = format!(
                        "React Hook {hook_text} has a complex expression in the dependency array. Extract it to a separate variable so it can be statically checked."
                    );
                    self.report(element, message);
                    continue;
                }
                Err(thrown) => return Err(thrown),
            };
            let mut maybe = element;
            while matches!(
                maybe.kind(),
                "MemberExpression" | "OptionalMemberExpression" | "ChainExpression"
            ) {
                let object = maybe.node("object").or_else(|| {
                    maybe
                        .node("expression")
                        .and_then(|expression| expression.node("object"))
                });
                maybe = object.ok_or(Thrown::Crash)?;
            }
            let outside = self.variables.through(hook.pure.component, maybe);
            keys.push((key.clone(), element));
            if outside && !external.contains(&key) {
                external.push(key);
            }
        }
        Ok((keys, external))
    }

    fn used_outside(&self, var: &Var<'s>, hook: &Hook<'s>, declared: Node<'s>) -> bool {
        let mut written = false;
        for reference in &var.references {
            if reference.write_expr.is_some() {
                if written {
                    return true;
                }
                written = true;
                continue;
            }
            if !self.variables.within(reference.from, hook.scope) && !declared.contains(reference.identifier) {
                return true;
            }
        }
        false
    }

    /// `scanForConstructions` and its reports.
    pub fn constructions(&mut self, hook: &Hook<'s>, call: &Call<'s>, keys: &[(String, Node<'s>)], declared: Node<'s>) {
        let line = self.context.file.lines.line(declared.start());
        for (key, _) in keys {
            let Some(found) = self.variables.in_scope(hook.pure.component, key) else {
                continue;
            };
            let var = self.variables.var(found);
            let Some(def) = var.defs.first() else { continue };
            let variable = def.kind == DefKind::Variable
                && def.node.is("VariableDeclarator")
                && def.node.node("id").is_some_and(|id| id.is("Identifier"));
            let kind = match def.kind {
                DefKind::Variable if variable => def.node.node("init").and_then(construction),
                DefKind::FunctionName if def.node.is("FunctionDeclaration") => Some("function"),
                DefKind::ClassName if def.node.is("ClassDeclaration") => Some("class"),
                _ => None,
            };
            let Some(kind) = kind else { continue };
            let outside = self.used_outside(&var, hook, declared);
            let name = def.name.name().unwrap_or_default();
            let (wrapper, made) = if kind == "function" {
                ("useCallback", "definition")
            } else {
                ("useMemo", "initialization")
            };
            let advice = format!("wrap the {made} of '{name}' in its own {wrapper}() Hook.");
            let advice = if outside {
                format!("To fix this, {advice}")
            } else {
                format!("Move it inside the {} callback. Alternatively, {advice}", call.name)
            };
            let causation = if matches!(kind, "conditional" | "logical expression") {
                "could make"
            } else {
                "makes"
            };
            let message = format!(
                "The '{name}' {kind} {causation} the dependencies of {} Hook (at line {line}) change on every render. {advice}",
                call.name
            );
            let init = def
                .node
                .node("init")
                .filter(|_| outside && def.kind == DefKind::Variable && kind == "function");
            match init {
                Some(init) => {
                    let edits = vec![
                        Edit::insert(init.start(), "useCallback("),
                        Edit::insert(init.end(), ")"),
                    ];
                    self.suggest(
                        def.node,
                        message,
                        format!("Wrap the {made} of '{name}' in its own {wrapper}() Hook."),
                        edits,
                    );
                }
                None => self.report(def.node, message),
            }
        }
    }
}
