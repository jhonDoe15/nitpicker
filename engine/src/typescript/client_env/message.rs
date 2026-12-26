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

/// What a finding is about.
pub struct Subject<'s> {
    pub name: &'s str,
    pub kind: Kind,
    pub source: Source,
    /// The other variables that the same statement needs.
    pub others: &'s [&'s str],
}

const MAX_OTHERS: usize = 5;

/// `, like `A`, `B` and 3 more`.
fn beside(others: &[&str]) -> String {
    if others.is_empty() {
        return String::new();
    }
    let named: Vec<String> = others.iter().take(MAX_OTHERS).map(|name| format!("`{name}`")).collect();
    match others.len().saturating_sub(MAX_OTHERS) {
        0 => format!(", like {}", named.join(", ")),
        more => format!(", like {} and {more} more", named.join(", ")),
    }
}

/// Why a variable is missing without which a module does not load. A public name can only have been read in a way that
/// the bundler does not replace.
fn unreplaced(app: &App, subject: &Subject) -> String {
    let text = written(app, subject.name);
    match (app.is_public(subject.name), app.bundler) {
        (true, Bundler::Next) => format!(
            "Next.js replaces only a spelled out `{text}`, not a name that is looked up or `process.env` as a whole"
        ),
        (_, Bundler::Vite) if subject.source == Source::Process => {
            "Vite replaces `import.meta.env`, not `process.env`".to_string()
        }
        _ => replaces(app),
    }
}

/// The variable first, why it is undefined, the client module that leads there, and the fix.
pub fn message(subject: &Subject, app: &App, through: &str) -> String {
    let Subject {
        name,
        kind,
        source,
        others,
    } = *subject;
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
            "`{name}` is undefined in the browser{}, and the module throws without it as soon as it loads \
             there{through}: {}. {fix} Or move what needs it into a module that only the server imports.",
            beside(others),
            unreplaced(app, subject)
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
