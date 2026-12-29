use super::sources::pattern;
use crate::typescript::missing_routes::code::{At, Expr, Module, Modules, Prop};
use crate::typescript::missing_routes::routes::Segment;
use fancy_regex::Regex;
use std::collections::HashSet;
use std::path::Path;
use std::rc::Rc;

const KNOWN: [&str; 24] = [
    "next",
    "@clerk/",
    "next-auth",
    "@auth/",
    "better-auth",
    "@supabase/ssr",
    "@supabase/auth-helpers-nextjs",
    "@auth0/",
    "jose",
    "jsonwebtoken",
    "@upstash/",
    "@vercel/functions",
    "@vercel/edge-config",
    "cookie",
    "bcrypt",
    "bcryptjs",
    "zod",
    "@prisma/",
    "drizzle-orm",
    "mongoose",
    "mongodb",
    "server-only",
    "crypto",
    "node:crypto",
];
const MAX_FILES: usize = 8;

pub struct Middleware {
    matchers: Option<Vec<Regex>>,
    may_answer: bool,
    named: Vec<String>,
    signs_in: bool,
}

fn is_known(source: &str) -> bool {
    KNOWN.iter().any(|known| {
        source == *known
            || source.starts_with(known) && (known.ends_with('/') || source[known.len()..].starts_with('/'))
    })
}

fn matcher(source: &str) -> Option<Regex> {
    let mut found = String::from("^");
    let mut depth = 0usize;
    let mut piece = String::new();
    let flush = |piece: &mut String, found: &mut String| {
        let many = piece.starts_with(':') && (piece.ends_with('*') || piece.ends_with('?'));
        if many {
            found.push_str(if piece.ends_with('*') {
                "(?:/.*)?"
            } else {
                "(?:/[^/]+)?"
            });
        } else {
            found.push('/');
            found.push_str(&pattern(piece));
        }
        piece.clear();
    };
    for (at, character) in source.strip_prefix('/')?.chars().chain(['/']).enumerate() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '/' if depth == 0 => {
                if at > 0 {
                    flush(&mut piece, &mut found);
                }
                continue;
            }
            _ => {}
        }
        piece.push(character);
    }
    found.push_str("/?$");
    if source == "/" {
        found = "^/$".to_string();
    }
    Regex::new(&found).ok()
}

fn matchers(modules: &Modules, module: &Rc<Module>) -> Option<Vec<Regex>> {
    let config = modules.resolve(&modules.exported(module, "config", 0)?, None);
    let Expr::Object(props) = &config.value else {
        return None;
    };
    let listed = props.iter().find_map(|prop| match prop {
        Prop::Pair(key, value) if key == "matcher" => Some(modules.resolve(&config.with(value), None)),
        _ => None,
    })?;
    let one = |at: At| match at.value {
        Expr::Str(source) => matcher(&source),
        _ => None,
    };
    match &listed.value {
        Expr::Array(each) => each
            .iter()
            .map(|value| one(modules.resolve(&listed.with(value), None)))
            .collect(),
        _ => one(listed).map(|only| vec![only]),
    }
}

fn read_with_imports(modules: &Modules, entry: Rc<Module>) -> Middleware {
    let mut found = Middleware {
        matchers: matchers(modules, &entry),
        may_answer: false,
        named: Vec::new(),
        signs_in: false,
    };
    let mut queue = vec![entry];
    let mut seen = HashSet::new();
    while let Some(module) = queue.pop() {
        if !seen.insert(module.path.clone()) {
            continue;
        }
        let answers = module.calls.iter().any(|call| match &call.callee {
            Expr::Member(_, name) => name == "rewrite",
            Expr::Global(name) => name == "fetch",
            Expr::Import(_, name) => name == "rewrite",
            _ => false,
        });
        let is_response = |of: &Expr| {
            let of = modules.resolve(&At::new(&module, of), None).value;
            matches!(of, Expr::Import(_, name) if name == "NextResponse")
        };
        let responds = module.calls.iter().any(|call| match &call.callee {
            Expr::Member(of, name) => name == "json" && call.args.len() == 1 && is_response(of),
            _ => false,
        });
        found.signs_in |= module.imports.iter().any(|source| source.starts_with("@auth0/"));
        found.may_answer |= responds;
        found.may_answer |= answers || seen.len() > MAX_FILES;
        let names = module.strings.iter().filter(|text| text.starts_with('/'));
        found.named.extend(names.cloned());
        for source in &module.imports {
            match modules.followed(source, &module) {
                Some(local) => queue.push(local),
                None => found.may_answer |= !is_known(source),
            }
        }
    }
    found
}

pub fn read(modules: &Modules, path: &Path) -> Middleware {
    match modules.load(path) {
        Some(module) => read_with_imports(modules, module),
        None => Middleware {
            matchers: None,
            may_answer: true,
            named: Vec::new(),
            signs_in: false,
        },
    }
}

impl Middleware {
    pub fn covers(&self, segments: &[Segment]) -> bool {
        let address: String = segments
            .iter()
            .map(|segment| match segment {
                Segment::Text(text) => format!("/{text}"),
                _ => "/x".to_string(),
            })
            .collect();
        let runs = self
            .matchers
            .as_ref()
            .is_none_or(|all| all.iter().any(|each| each.is_match(&address).unwrap_or(true)));
        let names = |named: &String| {
            let named = named.trim_end_matches('/');
            let is_folder = named.matches('/').count() > 1;
            address == named || is_folder && address.starts_with(&format!("{named}/"))
        };
        let is_sign_in = self.signs_in && (address == "/auth" || address.starts_with("/auth/"));
        runs && (self.may_answer || is_sign_in || self.named.iter().any(names))
    }
}
