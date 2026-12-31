//! The calls that read a token, with and without checking its signature.
const JSONWEBTOKEN: &str = "`verify` of `jsonwebtoken`";
const NEST: &str = "`verifyAsync` of `JwtService`";
pub const JOSE: &str = "`jwtVerify` of `jose`";
const HONO: &str = "`verify` of `hono/jwt`";
const FAST: &str = "`createVerifier` of `fast-jwt`";
const SIMPLE: &str = "`decode` of `jwt-simple` without its third argument";
const WORKERS: &str = "`verify` of `@tsndr/cloudflare-worker-jwt`";
pub const FASTIFY: &str = "`jwtVerify` of `@fastify/jwt`";

#[derive(Clone, Copy)]
pub enum Reads {
    Unchecked(&'static str),
    Checked,
}

const fn unchecked(source: &'static str, name: &'static str, check: &'static str) -> Call {
    (source, name, Reads::Unchecked(check))
}

const fn checked(source: &'static str, name: &'static str) -> Call {
    (source, name, Reads::Checked)
}

type Call = (&'static str, &'static str, Reads);

const CALLS: [Call; 22] = [
    unchecked("jsonwebtoken", "decode", JSONWEBTOKEN),
    checked("jsonwebtoken", "verify"),
    unchecked("@nestjs/jwt", "decode", NEST),
    checked("@nestjs/jwt", "verify"),
    checked("@nestjs/jwt", "verifyAsync"),
    unchecked("jose", "decodeJwt", JOSE),
    checked("jose", "jwtVerify"),
    checked("jose", "compactVerify"),
    checked("jose", "jwtDecrypt"),
    unchecked("jwt-decode", "default", JOSE),
    unchecked("jwt-decode", "jwtDecode", JOSE),
    unchecked("jwt-decode", "jwt_decode", JOSE),
    unchecked("hono/jwt", "decode", HONO),
    checked("hono/jwt", "verify"),
    unchecked("fast-jwt", "decoder", FAST),
    checked("fast-jwt", "verifier"),
    checked("jwt-simple", "decode"),
    unchecked("@tsndr/cloudflare-worker-jwt", "decode", WORKERS),
    checked("@tsndr/cloudflare-worker-jwt", "verify"),
    checked("next-auth/jwt", "decode"),
    checked("next-auth/jwt", "getToken"),
    unchecked("jose", "decode", JOSE),
];

/// A name of a package: what it is, what it is called on there, and the name called.
pub struct Target<'s> {
    pub source: &'s str,
    pub owner: &'s str,
    pub name: &'s str,
}

/// What a call does to the token it is given.
pub fn reads(target: &Target, turns_off: bool) -> Option<Reads> {
    let source = target.source.strip_prefix("npm:").unwrap_or(target.source);
    let source = source
        .rfind('@')
        .filter(|at| *at > 0)
        .map_or(source, |at| &source[..at]);
    match (source, target.name) {
        ("jose", "decode") if !target.owner.ends_with("UnsecuredJWT") => None,
        ("jwt-simple", "decode") if turns_off => Some(Reads::Unchecked(SIMPLE)),
        (_, name) => CALLS
            .iter()
            .find(|(of, called, _)| (*of, *called) == (source, name))
            .map(|(_, _, reads)| *reads),
    }
}

/// A middleware that a package builds and that verifies before the handler runs.
pub fn verifies_requests(source: &str, name: &str) -> bool {
    matches!(
        (source, name),
        ("express-jwt", "expressjwt" | "default")
            | ("hono/jwt", "jwt")
            | ("@nestjs/passport", "AuthGuard")
            | ("passport", "authenticate")
            | ("express-oauth2-jwt-bearer", "auth")
    )
}
