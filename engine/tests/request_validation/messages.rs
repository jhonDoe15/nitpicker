//! The whole message of each kind of finding, so that the tests settle its wording and the advised fix.

fn others(names: &[&str]) -> String {
    match names.len() {
        1 => String::new(),
        2 => " and 1 other request class".to_string(),
        count => format!(" and {} other request classes", count - 1),
    }
}

fn erased(names: &[&str], fix: &str) -> String {
    let classes: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    format!(
        "The rules of {} never run here: the written type is no class, so nothing of it is left in the compiled code \
         and validation does not know what to check. {fix}",
        classes.join(" and ")
    )
}

fn unnested(field: &str, class: &str, marks: &[&str]) -> String {
    let each = if marks.contains(&"list") { "{ each: true }" } else { "" };
    let typed = if marks.contains(&"typed") {
        String::new()
    } else {
        format!(" and `@Type(() => {class})`")
    };
    format!(
        "The rules of `{class}` never run for `{field}`: validation goes into a nested object only where \
         `@ValidateNested` is written, so a request with wrong values in it gets through. Add \
         `@ValidateNested({each})`{typed}."
    )
}

fn untyped(field: &str, class: &str, marks: &[&str]) -> String {
    let effect = match marks {
        ["dropped"] => "and `whitelist` drops every value in it, right or wrong",
        ["refused"] => "and `forbidNonWhitelisted` refuses every value in it, right or wrong",
        _ => "so a request with wrong values in it gets through",
    };
    format!(
        "The rules of `{class}` never run for `{field}`: without `@Type`, the value stays a plain object, on which \
         `@ValidateNested` finds no rules, {effect}. Add `@Type(() => {class})` from class-transformer."
    )
}

/// The message for a kind of finding and the names in it, such as `unnested lines Line list`.
pub fn message(kind: &str) -> String {
    let words: Vec<&str> = kind.split(' ').collect();
    match words.as_slice() {
        ["unpiped", names @ ..] => format!(
            "The rules of `{}`{} never run: class-validator decorators check nothing by themselves, and this \
             application registers no pipe. Add `app.useGlobalPipes(new ValidationPipe())` after creating the \
             application.",
            names[0],
            others(names)
        ),
        ["connected", names @ ..] => format!(
            "The rules of `{}`{} never run for messages: `connectMicroservice` takes over no pipe of the \
             application. Call `app.useGlobalPipes(new ValidationPipe())` before it, and give it \
             `{{ inheritAppConfig: true }}` as the second argument.",
            names[0],
            others(names)
        ),
        ["late", class] => format!(
            "The rules of `{class}` never run for messages: `connectMicroservice` takes over the pipes that are there \
             when it is called, and this application registers its pipe after it. Call `app.useGlobalPipes` before \
             `connectMicroservice`."
        ),
        ["handler", class] => format!(
            "The rules of `{class}` never run here: class-validator decorators check nothing by themselves, and no \
             pipe stands before this handler. Add `@UsePipes(new ValidationPipe())` to it, or register the pipe for \
             the whole application."
        ),
        ["gateway", class] => format!(
            "The rules of `{class}` never run here: the pipes of the application do not reach a websocket gateway. \
             Add `@UsePipes(new ValidationPipe())` to the gateway or to this handler."
        ),
        ["list", class] => format!(
            "The rules of `{class}` never run here: the type of a list is lost when the code is compiled, so \
             validation does not know what the items are. Read it with `new ParseArrayPipe({{ items: {class} }})`, \
             or take a class whose field holds the list."
        ),
        ["type-import", class] => format!(
            "The rules of `{class}` never run here: a type-only import leaves nothing of the class in the compiled \
             code, so validation does not know what to check. Import `{class}` without `type`."
        ),
        ["mapped", helper, class] => {
            let keys = if *helper == "PartialType" { "" } else { ", [...]" };
            erased(
                &[class],
                &format!("Take a class that extends `{helper}({class}{keys})`."),
            )
        }
        ["extended", class] => erased(&[class], &format!("Take a class that extends `{class}`.")),
        ["union", classes @ ..] => erased(
            classes,
            "Take one class, or a pipe on the parameter that picks the class.",
        ),
        ["nullish", class] => erased(
            &[class],
            "Write the parameter with `?` instead, after the required ones.",
        ),
        ["unnested", field, class, marks @ ..] => unnested(field, class, marks),
        ["untyped", field, class, marks @ ..] => untyped(field, class, marks),
        _ => panic!("no message for {kind}"),
    }
}
