use crate::rust::rules::support::{View, arguments, outer_function, reads};

const TESTS: &[&str] = &[
    "if_expression",
    "while_expression",
    "match_expression",
    "let_declaration",
    "try_expression",
];

#[derive(Default)]
pub struct Choice {
    pub callers: bool,
    parameters: Vec<usize>,
    fields: Vec<OwnField>,
    fixed: Vec<usize>,
}

struct OwnField {
    path: String,
    held_true: Option<String>,
}

impl OwnField {
    fn may_differ(&self, other: &OwnField) -> bool {
        self.path == other.path && (self.held_true.is_none() || self.held_true != other.held_true)
    }
}

struct Parameter<'f> {
    name: &'f str,
    optional: bool,
}

struct Test {
    asked: u32,
    around: bool,
    held_true: bool,
}

impl Choice {
    pub fn of(view: &View, call: u32) -> Choice {
        let fixed = arguments(view, call).into_iter().enumerate();
        let fixed = fixed
            .filter(|(_, argument)| literal(view, *argument))
            .map(|(at, _)| at)
            .collect();
        let mut choice = Choice {
            fixed,
            ..Choice::default()
        };
        let Some(function) = outer_function(view, call) else {
            return choice;
        };
        let (parameters, constants) = (parameters(view, function), constants(view, function));
        for test in tests(view, function, call) {
            let text = view.text(test.asked);
            choice.callers |= constants.iter().any(|name| reads(view, test.asked, name));
            for (at, one) in parameters
                .iter()
                .enumerate()
                .filter(|(_, one)| reads(view, test.asked, one.name))
            {
                choice.callers |= one.optional || test.around && picks_a_variant(text, one.name);
                choice.parameters.push(at);
            }
            let held_true = test.held_true.then(|| text.to_string());
            let own = own_fields(view, test.asked).into_iter();
            choice.fields.extend(own.map(|path| OwnField {
                path,
                held_true: held_true.clone(),
            }));
        }
        choice
    }

    pub fn rules_out(&self, call: &Choice, root: &Choice) -> bool {
        self.parameters.iter().any(|at| call.fixed.contains(at))
            || self
                .fields
                .iter()
                .any(|field| root.fields.iter().any(|other| field.may_differ(other)))
    }
}

fn tests(view: &View, function: u32, call: u32) -> Vec<Test> {
    let start = |node: u32| view.nodes[node as usize].start;
    let holds = |node: u32| start(node) <= start(call) && start(call) < view.nodes[node as usize].end;
    let leaves = |node: u32| view.below(node).any(|inner| view.kind(inner) == "return_expression");
    let before = view
        .below(function)
        .filter(|node| start(*node) < start(call) && TESTS.contains(&view.kind(*node)));
    let test = |node: u32| {
        let around = holds(node);
        let (asked, counts) = match view.kind(node) {
            "if_expression" => (view.field(node, "condition")?, around || leaves(node)),
            "while_expression" => (view.field(node, "condition")?, around),
            "match_expression" => (view.field(node, "value")?, around || leaves(node)),
            "let_declaration" => (view.field(node, "value")?, view.field(node, "alternative").is_some()),
            _ => {
                let tried = *view.children(node).first()?;
                (tried, !around && view.kind(tried) == "identifier")
            }
        };
        let held_true = view.field(node, "consequence").is_some_and(holds);
        (counts && !holds(asked)).then_some(Test {
            asked,
            around,
            held_true,
        })
    };
    before.filter_map(test).collect()
}

fn picks_a_variant(asked: &str, name: &str) -> bool {
    let bare = |text: &str| text.trim().trim_start_matches(['&', '*']) == name;
    let compared = asked.split("&&").flat_map(|part| part.split("||")).any(|part| {
        let sides = part.split_once("==").or_else(|| part.split_once("!="));
        sides.is_some_and(|(left, right)| bare(left) && right.contains("::"))
    });
    let matched = asked
        .split("matches!(")
        .skip(1)
        .any(|rest| rest.split(',').next().is_some_and(bare));
    let opened = asked.starts_with("let ") && asked.rsplit_once('=').is_some_and(|(_, value)| bare(value));
    let listed = asked.strip_prefix('(').and_then(|list| list.strip_suffix(')'));
    let among = listed.is_some_and(|list| list.split(',').any(bare));
    bare(asked) || among || compared || matched || opened
}

fn parameters<'f>(view: &View<'f>, function: u32) -> Vec<Parameter<'f>> {
    let Some(list) = view.field(function, "parameters") else {
        return Vec::new();
    };
    let typed = view.children(list).iter().filter(|one| view.kind(**one) == "parameter");
    let parameter = |one: &u32| {
        let text = |field: &str| {
            view.field(*one, field)
                .map(|inner| view.text(inner))
                .unwrap_or_default()
        };
        let ty = text("type").trim_start_matches('&').trim_start_matches("mut ");
        Parameter {
            name: text("pattern"),
            optional: ty == "bool" || ty.starts_with("Option<"),
        }
    };
    typed.map(parameter).collect()
}

fn constants<'f>(view: &View<'f>, function: u32) -> Vec<&'f str> {
    let Some(list) = view.field(function, "type_parameters") else {
        return Vec::new();
    };
    let constants = view
        .children(list)
        .iter()
        .filter(|one| view.kind(**one) == "const_parameter");
    constants
        .filter_map(|one| view.field(*one, "name"))
        .map(|name| view.text(name))
        .collect()
}

fn own_fields(view: &View, asked: u32) -> Vec<String> {
    let inside = |node: u32| {
        view.parent(node)
            .is_some_and(|outer| view.kind(outer) == "field_expression" || view.field(outer, "function") == Some(node))
    };
    let fields = view
        .below(asked)
        .filter(|node| view.kind(*node) == "field_expression" && !inside(*node));
    fields
        .map(|node| view.text(node))
        .filter(|text| text.starts_with("self."))
        .map(String::from)
        .collect()
}

fn literal(view: &View, node: u32) -> bool {
    match view.kind(node) {
        "reference_expression" | "unary_expression" => {
            view.children(node).last().is_some_and(|inner| literal(view, *inner))
        }
        kind => kind.ends_with("_literal") || view.text(node) == "None",
    }
}
