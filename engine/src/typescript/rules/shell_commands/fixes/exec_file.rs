//! `execFileFix`: a template command of `exec` becomes `execFile` with one argument per word.
use super::{SHELL_SYNTAX, quoted};
use crate::typescript::rules::Context;
use crate::typescript::rules::shell_commands::CHILD_PROCESS;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{has_comment_in, is_plain_object, key_name, text_of};
use crate::typescript::rules::support::nodes::imported_name;
use crate::typescript::rules::support::nodes::{cooked, name_of};
use crate::typescript::rules::support::view::Node;
use crate::typescript::strings::is_space;

const FILE_FORMS: &[(&str, &str)] = &[("exec", "execFile"), ("execSync", "execFileSync")];

enum Part<'v> {
    Text(String),
    Expression(Node<'v>),
}

type Word<'v> = Vec<Part<'v>>;

fn template_text(text: &str) -> String {
    text.replace('\\', "\\\\").replace('`', "\\`").replace("${", "\\${")
}

fn argument_source(context: &Context, parts: &[Part]) -> String {
    match parts {
        [Part::Text(text)] => quoted(text),
        [Part::Expression(node)] if node.is("Literal") || node.is("TemplateLiteral") => {
            text_of(context, *node).to_string()
        }
        [Part::Expression(node)] => format!("String({})", text_of(context, *node)),
        _ => {
            let body: String = parts
                .iter()
                .map(|part| match part {
                    Part::Text(text) => template_text(text),
                    Part::Expression(node) => format!("${{{}}}", text_of(context, *node)),
                })
                .collect();
            format!("`{body}`")
        }
    }
}

fn push_pieces(words: &mut Vec<Word>, text: &str) {
    for (index, piece) in text.split(is_space).enumerate() {
        if index > 0 {
            words.push(Vec::new());
        }
        if let Some(word) = words.last_mut().filter(|_| !piece.is_empty()) {
            word.push(Part::Text(piece.to_string()));
        }
    }
}

fn words_of<'v>(template: Node<'v>) -> Option<Vec<Word<'v>>> {
    let expressions = template.nodes("expressions");
    let mut words: Vec<Word> = vec![Vec::new()];
    for (index, quasi) in template.nodes("quasis").into_iter().enumerate() {
        push_pieces(&mut words, &cooked(quasi)?);
        if let (Some(expression), Some(word)) = (expressions.get(index), words.last_mut()) {
            word.push(Part::Expression(*expression));
        }
    }
    words.retain(|word| !word.is_empty());
    Some(words)
}

/// A program written out, and no text a shell would read as more than text.
fn is_clean(words: &[Word]) -> bool {
    let fixed_program = words.first().is_some_and(|program| {
        program
            .iter()
            .all(|part| matches!(part, Part::Text(text) if !text.contains('=')))
    });
    fixed_program
        && words
            .iter()
            .flatten()
            .all(|part| !matches!(part, Part::Text(text) if SHELL_SYNTAX.is_match(text)))
}

fn local_name(program: Node, imported: &str) -> Option<String> {
    let imports = program.nodes("body").into_iter().filter(|statement| {
        statement.is("ImportDeclaration")
            && statement
                .node("source")
                .and_then(|source| source.text("value"))
                .is_some_and(|source| CHILD_PROCESS.contains(&source.as_ref()))
    });
    imports
        .flat_map(|statement| statement.nodes("specifiers"))
        .find(|specifier| specifier.is("ImportSpecifier") && imported_name(*specifier).as_deref() == Some(imported))
        .and_then(|specifier| name_of(specifier.node("local")))
}

fn renamed_callee(context: &Context, callee: Node, name: &str, target: &str) -> Option<Edit> {
    if callee.is("Identifier") {
        let program = context.estree?.0.program();
        let local = local_name(program, target)?;
        return (local_name(program, name) == name_of(Some(callee)))
            .then(|| Edit::replace(callee.start(), callee.end(), local));
    }
    let property = callee
        .node("property")
        .filter(|_| callee.is("MemberExpression") && !callee.flag("computed"))?;
    Some(Edit::replace(property.start(), property.end(), target))
}

/// A callback, or options that choose no shell.
fn is_kept_argument(argument: Node) -> bool {
    argument.kind().contains("Function")
        || (is_plain_object(Some(argument))
            && !argument
                .nodes("properties")
                .into_iter()
                .any(|property| key_name(property).as_deref() == Some("shell")))
}

pub fn exec_file_fix(context: &Context, call: Node, name: &str) -> Option<Vec<Edit>> {
    let (_, target) = FILE_FORMS.iter().find(|(shell, _)| *shell == name)?;
    let arguments = call.nodes("arguments");
    let (template, rest) = arguments.split_first()?;
    if !template.is("TemplateLiteral") || !rest.iter().all(|argument| is_kept_argument(*argument)) {
        return None;
    }
    let words = words_of(*template).filter(|words| is_clean(words))?;
    if has_comment_in(context, call.start(), call.end()) {
        return None;
    }
    let renamed = renamed_callee(context, call.node("callee")?, name, target)?;
    let (program, rest) = words.split_first()?;
    let list: Vec<String> = rest.iter().map(|word| argument_source(context, word)).collect();
    let text = format!("{}, [{}]", argument_source(context, program), list.join(", "));
    Some(vec![renamed, Edit::replace(template.start(), template.end(), text)])
}
