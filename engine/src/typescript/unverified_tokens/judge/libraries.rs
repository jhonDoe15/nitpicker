//! The calls that read a token, with and without checking its signature.
const JSONWEBTOKEN: &str = "`verify` of `jsonwebtoken`";
const NEST: &str = "`verifyAsync` of `JwtService`";
pub const JOSE: &str = "`jwtVerify` of `jose`";
const HONO: &str = "`verify` of `hono/jwt`";
const FAST: &str = "`createVerifier` of `fast-jwt`";
const SIMPLE: &str = "`decode` of `jwt-simple` without its third argument";
const WORKERS: &str = "`verify` of `@tsndr/cloudflare-worker-jwt`";
pub const FASTIFY: &str = "`jwtVerify` of `@fastify/jwt`";

pub enum Reads {
    Unchecked(&'static str),
    Checked,
}

/// What a call of `name` from the package `source` does to the token it is given. `owner` is what it is called on.
pub fn reads(source: &str, owner: &str, name: &str, turns_off: bool) -> Option<Reads> {
    use Reads::{Checked, Unchecked};
    let source = source.strip_prefix("npm:").unwrap_or(source);
    let source = source
        .rfind('@')
        .filter(|at| *at > 0)
        .map_or(source, |at| &source[..at]);
    Some(match (source, name) {
        ("jsonwebtoken", "decode") => Unchecked(JSONWEBTOKEN),
        ("jsonwebtoken", "verify") => Checked,
        ("@nestjs/jwt", "decode") => Unchecked(NEST),
        ("@nestjs/jwt", "verify" | "verifyAsync") => Checked,
        ("jose", "decodeJwt") => Unchecked(JOSE),
        ("jose", "decode") if owner.ends_with("UnsecuredJWT") => Unchecked(JOSE),
        ("jose", "jwtVerify" | "compactVerify" | "jwtDecrypt") => Checked,
        ("jwt-decode", "default" | "jwtDecode" | "jwt_decode") => Unchecked(JOSE),
        ("hono/jwt", "decode") => Unchecked(HONO),
        ("hono/jwt", "verify") => Checked,
        ("fast-jwt", "decoder") => Unchecked(FAST),
        ("fast-jwt", "verifier") => Checked,
        ("jwt-simple", "decode") if turns_off => Unchecked(SIMPLE),
        ("jwt-simple", "decode") => Checked,
        ("@tsndr/cloudflare-worker-jwt", "decode") => Unchecked(WORKERS),
        ("@tsndr/cloudflare-worker-jwt", "verify") => Checked,
        ("next-auth/jwt", "decode" | "getToken") => Checked,
        _ => return None,
    })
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
