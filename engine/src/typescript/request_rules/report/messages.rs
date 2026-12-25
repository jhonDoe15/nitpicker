//! The words of the findings.
fn others(names: &[&str]) -> String {
    match names.len() {
        1 => String::new(),
        2 => " and 1 other request class".to_string(),
        count => format!(" and {} other request classes", count - 1),
    }
}

pub fn unpiped(names: &[&str]) -> String {
    format!(
        "The rules of `{}`{} never run: class-validator decorators check nothing by themselves, and this application \
         registers no pipe. Add `app.useGlobalPipes(new ValidationPipe())` after creating the application.",
        names[0],
        others(names)
    )
}

pub fn connected(names: &[&str]) -> String {
    format!(
        "The rules of `{}`{} never run for messages: `connectMicroservice` takes over no pipe of the application. Call \
         `app.useGlobalPipes(new ValidationPipe())` before it, and give it `{{ inheritAppConfig: true }}` as the \
         second \
         argument.",
        names[0],
        others(names)
    )
}

pub fn late(class: &str) -> String {
    format!(
        "The rules of `{class}` never run for messages: `connectMicroservice` takes over the pipes that are there when \
         it is called, and this application registers its pipe after it. Call `app.useGlobalPipes` before \
         `connectMicroservice`."
    )
}

pub fn handler(class: &str) -> String {
    format!(
        "The rules of `{class}` never run here: class-validator decorators check nothing by themselves, and no pipe \
         stands before this handler. Add `@UsePipes(new ValidationPipe())` to it, or register the pipe for the whole \
         application."
    )
}

pub fn gateway(class: &str) -> String {
    format!(
        "The rules of `{class}` never run here: the pipes of the application do not reach a websocket gateway. Add \
         `@UsePipes(new ValidationPipe())` to the gateway or to this handler."
    )
}

pub fn list(class: &str) -> String {
    format!(
        "The rules of `{class}` never run here: the type of a list is lost when the code is compiled, so validation \
         does not know what the items are. Read it with `new ParseArrayPipe({{ items: {class} }})`, or take a class \
         whose field holds the list."
    )
}

pub fn type_import(class: &str) -> String {
    format!(
        "The rules of `{class}` never run here: a type-only import leaves nothing of the class in the compiled \
         code, so \
         validation does not know what to check. Import `{class}` without `type`."
    )
}

fn erased(names: &[&str], fix: &str) -> String {
    let classes: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    format!(
        "The rules of {} never run here: the written type is no class, so nothing of it is left in the compiled code \
         and validation does not know what to check. {fix}",
        classes.join(" and ")
    )
}

pub fn mapped(helper: &str, class: &str) -> String {
    let keys = if helper == "PartialType" { "" } else { ", [...]" };
    erased(
        &[class],
        &format!("Take a class that extends `{helper}({class}{keys})`."),
    )
}

pub fn extended(class: &str) -> String {
    erased(&[class], &format!("Take a class that extends `{class}`."))
}

pub fn union(classes: &[&str]) -> String {
    erased(
        classes,
        "Take one class, or a pipe on the parameter that picks the class.",
    )
}

pub fn nullish(class: &str) -> String {
    erased(
        &[class],
        "Write the parameter with `?` instead, after the required ones.",
    )
}

pub fn unnested(field: &str, class: &str, is_list: bool, is_typed: bool, import: &str) -> String {
    let each = if is_list { "{ each: true }" } else { "" };
    let typed = if is_typed {
        String::new()
    } else {
        format!(" and `@Type(() => {class})`{import}")
    };
    format!(
        "The rules of `{class}` never run for `{field}`: validation goes into a nested object only where \
         `@ValidateNested` is written, so a request with wrong values in it gets through. Add \
         `@ValidateNested({each})`{typed}."
    )
}

pub fn untyped(field: &str, class: &str, strips: bool, refuses: bool, import: &str) -> String {
    let effect = match (strips, refuses) {
        (true, true) => "and `forbidNonWhitelisted` refuses every value in it, right or wrong",
        (true, false) => "and `whitelist` drops every value in it, right or wrong",
        (false, _) => "so a request with wrong values in it gets through",
    };
    format!(
        "The rules of `{class}` never run for `{field}`: without `@Type`, the value stays a plain object, on which \
         `@ValidateNested` finds no rules, {effect}. Add `@Type(() => {class})` from class-transformer{import}."
    )
}
