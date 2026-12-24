use super::apps::names::Source;
use super::apps::{App, Bundler};
use super::code::reads::Kind;

fn replaces(app: &App) -> String {
    let prefix = app.prefix();
    match app.bundler {
        Bundler::Next => {
            format!("Next.js puts only variables that start with `{prefix}` into browser code")
        }
        Bundler::Vite => {
            format!("Vite puts only variables that start with `{prefix}` into `import.meta.env`")
        }
        Bundler::ReactScripts => {
            format!("Create React App puts only variables that start with `{prefix}` into browser code")
        }
    }
}

/// The text that reads a public variable so that the bundler replaces it.
fn written(app: &App, name: &str) -> String {
    match app.bundler {
        Bundler::Vite => format!("import.meta.env.{name}"),
        _ => format!("process.env.{name}"),
    }
}

fn fix(app: &App, name: &str) -> String {
    let public = app.public_name(name);
    let read = written(app, &public);
    if public == name {
        return format!("Write `{read}` where the value is needed.");
    }
    let server = match app.bundler {
        Bundler::Next => "Read it on the server, in a Server Component, `getServerSideProps` or a route,",
        _ => "Keep it on the server",
    };
    format!(
        "{server} and pass on what the browser needs. Only if the value may be public, rename it to \
         `{public}` and read `{read}`, spelled out."
    )
}

/// The variable first, why it is undefined, the client module that leads there, and the fix.
pub fn message(kind: Kind, source: Source, name: &str, app: &App, through: &str) -> String {
    let fix = fix(app, name);
    let replaces = replaces(app);
    let text = written(app, name);
    match kind {
        Kind::Private if app.bundler == Bundler::Vite && source == Source::Process => format!(
            "`{name}` is undefined in the browser: Vite replaces `import.meta.env`, not `process.env`, and this code \
             runs in the browser{through}. {fix}"
        ),
        Kind::Private => {
            format!("`{name}` is undefined in the browser: {replaces}, and this code runs there{through}. {fix}")
        }
        Kind::Throws => format!(
            "`{name}` is undefined in the browser, and the module throws without it as soon as it loads \
             there{through}: {replaces}. {fix} Or move what needs it into a module that only the server imports."
        ),
        Kind::Template => format!(
            "A variable whose name starts with `{name}` is looked up by a computed name, which is undefined in the \
             browser: Next.js replaces only the text `process.env.NEXT_PUBLIC_...`. This code runs in the browser\
             {through}. List the variables, each written out."
        ),
        Kind::Unspelled | Kind::Handed => format!(
            "`{name}` is undefined in the browser: Next.js replaces only a spelled out `{text}`, and `process.env` \
             itself is empty there. This code runs in the browser{through}. {fix}"
        ),
        Kind::Computed => format!(
            "`{name}` is looked up by a computed name, which is undefined in the browser: Next.js replaces only the \
             text `process.env.NEXT_PUBLIC_...`. This code runs in the browser{through}. Pass the value, written \
             out as \
             `{text}`, instead of its name."
        ),
    }
}
