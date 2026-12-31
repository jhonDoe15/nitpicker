//! PMD's `NcssCountRule`: the statements and declarations of a method or type, comments and blank lines left out.
use super::{Limit, executable_hit, executables, has_option, limit, operations, sums, types};
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit_with;
use crate::java::pmd::coded::naming::printable_kind;

const METHOD: Limit = ("methodReportLevel", 60);
const CLASS: Limit = ("classReportLevel", 1500);
pub const LIMITS: &[Limit] = &[METHOD, CLASS];
pub const OPTIONS: (&str, &[&str]) = ("ncssOptions", &["countImports"]);

/// What PMD shows as the highest count of a type without methods: the maximum of no numbers, cut to an `int`.
const NO_METHOD: i64 = i32::MIN as i64;

/// The nodes PMD counts once and does not look into.
const CLOSED: &[&str] = &[
    "ExpressionStatement",
    "ExplicitConstructorInvocation",
    "ContinueStatement",
    "BreakStatement",
    "ReturnStatement",
];
const COUNTED: &[&str] = &[
    "EnumDeclaration",
    "AnnotationTypeDeclaration",
    "FieldDeclaration",
    "MethodDeclaration",
    "ConstructorDeclaration",
    "WhileStatement",
    "SwitchStatement",
    "ExplicitConstructorInvocation",
    "ContinueStatement",
    "BreakStatement",
    "ReturnStatement",
    "DoStatement",
    "ForStatement",
    "SynchronizedStatement",
    "CatchClause",
    "ThrowStatement",
    "FinallyClause",
    "LabeledStatement",
    "SwitchLabel",
    "Initializer",
    "AssertStatement",
];

pub fn ncss_count(ctx: &Ctx, out: &mut Vec<Hit>) {
    let imports = if has_option(ctx, OPTIONS, "countImports") {
        (ctx.all("ImportDeclaration").len() + ctx.all("PackageDeclaration").len()) as i64
    } else {
        0
    };
    let sizes = sums(
        ctx,
        |node| own(ctx, node, imports),
        |node| CLOSED.contains(&ctx.name(node)),
    );
    let of = |node: u32| sizes[node as usize];
    let (method_level, class_level) = (limit(ctx, METHOD), limit(ctx, CLASS));
    for executable in executables(ctx) {
        if of(executable) >= method_level {
            out.push(executable_hit(ctx, executable, &[&of(executable).to_string()]));
        }
    }
    for declaration in types(ctx) {
        if of(declaration) >= class_level {
            let highest = operations(ctx, declaration).into_iter().map(of).max();
            let shown = format!("{} (Highest = {})", of(declaration), highest.unwrap_or(NO_METHOD));
            let name = ctx.text(declaration, "SimpleName");
            out.push(hit_with(
                declaration,
                &[printable_kind(ctx, declaration), &name, &shown],
            ));
        }
    }
}

fn own(ctx: &Ctx, node: u32, imports: i64) -> i64 {
    let parent_is = |node: u32, name: &str| ctx.parent(node).is_some_and(|parent| ctx.is(parent, name));
    match ctx.name(node) {
        "ClassDeclaration" => 1 + imports,
        "IfStatement" => 1 + i64::from(ctx.flag(node, "Else")),
        "LocalVariableDeclaration" => i64::from(!parent_is(node, "ForInit")),
        "ExpressionStatement" => i64::from(!ctx.parent(node).is_some_and(|parent| parent_is(parent, "ForUpdate"))),
        name => i64::from(COUNTED.contains(&name)),
    }
}
