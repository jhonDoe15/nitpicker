//! What `unverified-token-trusted` reports and leaves alone. `« »` in a case marks the call it reports; a case without
//! marks is silent. The rule follows a token through the modules of a project, so every case is a project of its own.
mod unverified_token;

use unverified_token::{assert_cases, findings};

macro_rules! cases {
    ($name:ident, $file:literal) => {
        #[test]
        fn $name() {
            assert_cases(
                stringify!($name),
                include_str!(concat!("unverified_token/", $file, ".txt")),
            );
        }
    };
}

cases!(
    a_decoded_token_is_followed_from_the_request_of_every_framework,
    "reported/frameworks"
);
cases!(every_way_to_trust_a_decoded_token_counts, "reported/trusted");
cases!(every_library_that_only_decodes_counts, "reported/libraries");
cases!(
    a_token_is_the_callers_wherever_the_request_carries_it,
    "reported/sources"
);
cases!(
    the_place_is_where_the_token_is_handed_to_the_decoder,
    "reported/helpers"
);
cases!(
    a_check_that_does_not_cover_the_token_changes_nothing,
    "reported/not-enough"
);

cases!(a_token_that_the_same_code_verifies_is_silent, "silent/verified");
cases!(a_token_that_was_verified_before_the_handler_is_silent, "silent/guarded");
cases!(a_token_that_the_server_already_knows_is_silent, "silent/stored");
cases!(a_read_that_decides_nothing_is_silent, "silent/harmless");
cases!(
    a_decode_that_verifies_or_reads_no_token_is_silent,
    "silent/other-decodes"
);
cases!(code_that_does_not_show_enough_is_silent, "silent/unclear");

cases!(
    ways_around_a_guard_are_told_apart_from_the_guarded_ones,
    "mixed/nest-app"
);
cases!(
    right_and_wrong_users_of_one_token_module_are_told_apart,
    "mixed/express-app"
);
cases!(
    pages_that_ask_an_api_are_told_apart_from_routes_that_ask_the_database,
    "mixed/next-app"
);

/// An Express route with this body, where `token` came with the request.
fn route(imports: &str, body: &str) -> String {
    format!(
        "--- src/server.ts
import express from 'express';
{imports}
import {{ prisma }} from './db';
const app = express();
app.post('/notes', async (req, res) => {{
  const token = req.headers.authorization.slice(7);
  {body}
}});
"
    )
}

fn only_message(group: &str, text: &str) -> String {
    let found = findings(group, text);
    assert_eq!(found.len(), 1, "{group}: {found:?}");
    found[0]["message"].as_str().expect("message").to_string()
}

fn expected(reads: &str, trusts: &str, forged: &str, check: &str) -> String {
    format!(
        "{reads} without checking its signature, and {trusts}. Anyone can write {forged}. Check it with {check} and \
         the key of whoever signed it, and trust only what that accepts."
    )
}

const JSONWEBTOKEN: &str = "import jwt from 'jsonwebtoken';";
const READS: &str = "`jwt.decode` reads the token";
const VERIFY: &str = "`verify` of `jsonwebtoken`";

#[test]
fn the_message_says_what_the_token_is_trusted_with() {
    let picks = "res.json(await prisma.note.findMany({ where: { ownerId: jwt.decode(token).sub } }));";
    let picks = only_message("picks", &route(JSONWEBTOKEN, picks));
    assert_eq!(
        picks,
        expected(READS, "its `sub` picks the records", "a token with any `sub`", VERIFY)
    );

    let decides = "if (jwt.decode(token).role !== 'admin') return res.sendStatus(403);
  res.json(await prisma.note.findMany());";
    let decides = only_message("decides", &route(JSONWEBTOKEN, decides));
    assert_eq!(
        decides,
        expected(
            READS,
            "its `role` decides who is let in",
            "a token with any `role`",
            VERIFY
        )
    );

    let signs = "const { email } = jwt.decode(token);
  res.json({ token: jwt.sign({ email }, process.env.JWT_SECRET) });";
    let signs = only_message("signs", &route(JSONWEBTOKEN, signs));
    let trusts = "its `email` goes into a new token or session";
    assert_eq!(signs, expected(READS, trusts, "a token with any `email`", VERIFY));

    let readable = "if (!jwt.decode(token)) return res.sendStatus(401);
  res.json(await prisma.note.findMany());";
    let readable = only_message("readable", &route(JSONWEBTOKEN, readable));
    let trusts = "every token that can be read is let in";
    assert_eq!(readable, expected(READS, trusts, "such a token by hand", VERIFY));
}

#[test]
fn a_decoded_token_that_becomes_the_user_of_the_request_is_named_as_that() {
    let middleware = "--- src/server.ts
import express from 'express';
import jwt from 'jsonwebtoken';
import { prisma } from './db';
const app = express();
app.use((req, res, next) => {
  req.user = jwt.decode(req.headers.authorization.slice(7));
  next();
});
app.get('/notes', async (req, res) => res.json(await prisma.note.findMany({ where: { ownerId: req.user.sub } })));
";
    let trusts = "it becomes the signed-in user";
    assert_eq!(
        only_message("user", middleware),
        expected(READS, trusts, "such a token by hand", VERIFY)
    );
}

#[test]
fn a_token_that_is_trusted_with_several_things_names_the_one_that_lets_the_caller_in() {
    let body = "const claims = jwt.decode(token);
  await prisma.visit.create({ data: { userId: claims.sub } });
  if (claims.role !== 'admin') return res.sendStatus(403);
  res.json({ token: jwt.sign({ sub: claims.sub }, process.env.JWT_SECRET) });";
    let message = only_message("several", &route(JSONWEBTOKEN, body));
    assert_eq!(
        message,
        expected(
            READS,
            "its `role` decides who is let in",
            "a token with any `role`",
            VERIFY
        )
    );
}

#[test]
fn the_advice_fits_the_library() {
    let advice = [
        (
            "jose",
            "import { decodeJwt } from 'jose';",
            "decodeJwt(token)",
            "`jwtVerify` of `jose`",
        ),
        (
            "jwt-decode",
            "import { jwtDecode } from 'jwt-decode';",
            "jwtDecode(token)",
            "`jwtVerify` of `jose`",
        ),
        (
            "hono",
            "import { decode } from 'hono/jwt';",
            "decode(token).payload",
            "`verify` of `hono/jwt`",
        ),
        (
            "fast-jwt",
            "import { createDecoder } from 'fast-jwt';\nconst read = createDecoder();",
            "read(token)",
            "`createVerifier` of `fast-jwt`",
        ),
        (
            "jwt-simple",
            "import jwt from 'jwt-simple';",
            "jwt.decode(token, process.env.JWT_SECRET, true)",
            "`decode` of `jwt-simple` without its third argument",
        ),
    ];
    for (group, import, call, check) in advice {
        let body = format!("res.json(await prisma.note.findMany({{ where: {{ ownerId: {call}.sub }} }}));");
        let (name, _) = call.split_once('(').expect("call");
        let reads = format!("`{name}` reads the token");
        let wanted = expected(&reads, "its `sub` picks the records", "a token with any `sub`", check);
        assert_eq!(only_message(group, &route(import, &body)), wanted);
    }
}

#[test]
fn a_token_parsed_by_hand_is_said_to_be() {
    let body = "const claims = JSON.parse(atob(token.split('.')[1]));
  res.json(await prisma.note.findMany({ where: { ownerId: claims.sub } }));";
    let reads = "The token is parsed by hand";
    let wanted = expected(
        reads,
        "its `sub` picks the records",
        "a token with any `sub`",
        "`jwtVerify` of `jose`",
    );
    assert_eq!(only_message("by-hand", &route("", body)), wanted);
}

#[test]
fn a_helper_is_named_and_the_advice_fits_the_library_inside_it() {
    let helper = "import { JwtService } from '@nestjs/jwt';
const service = new JwtService({});
const claimsOf = (token) => service.decode(token);";
    let body = "res.json(await prisma.note.findMany({ where: { ownerId: claimsOf(token).sub } }));";
    let reads = "`claimsOf` reads the token";
    let check = "`verifyAsync` of `JwtService`";
    let wanted = expected(reads, "its `sub` picks the records", "a token with any `sub`", check);
    assert_eq!(only_message("helper", &route(helper, body)), wanted);
}

fn subjects(group: &str, text: &str) -> Vec<String> {
    let subject = |found: &serde_json::Value| found["data"]["subject"].as_str().expect("subject").to_string();
    findings(group, text).iter().map(subject).collect()
}

#[test]
fn a_finding_is_known_by_the_route_and_not_by_names_or_lines_inside_it() {
    let before = "const claims = jwt.decode(token);
  res.json(await prisma.note.findMany({ where: { ownerId: claims.sub } }));";
    let after = "const limit = Number(req.query.limit);

  const { sub: ownerId } = jwt.decode(token);
  res.json(await prisma.note.findMany({ where: { ownerId }, take: limit }));";
    assert_eq!(subjects("before", &route(JSONWEBTOKEN, before)), ["POST /notes"]);
    assert_eq!(subjects("after", &route(JSONWEBTOKEN, after)), ["POST /notes"]);
}

#[test]
fn a_finding_is_known_by_the_method_or_function_around_it() {
    let text = "--- src/notes.controller.ts
import { Controller, Delete, Get, Headers } from '@nestjs/common';
import { JwtService } from '@nestjs/jwt';
import { prisma } from './db';
@Controller('notes')
export class NotesController {
  constructor(private readonly jwt: JwtService) {}
  @Get()
  list(@Headers('authorization') header: string) {
    return prisma.note.findMany({ where: { ownerId: this.jwt.decode(header.slice(7)).sub } });
  }
  @Delete()
  async clear(@Headers('authorization') header: string, @Headers('x-delegate') delegate: string) {
    await prisma.note.deleteMany({ where: { ownerId: this.jwt.decode(header.slice(7)).sub } });
    await prisma.note.deleteMany({ where: { ownerId: this.jwt.decode(delegate).sub } });
  }
}
--- app/api/notes/route.ts
import { decodeJwt } from 'jose';
import { prisma } from '../../../src/db';
export async function GET(request: Request) {
  const { sub } = decodeJwt(request.headers.get('authorization')!.slice(7));
  return Response.json(await prisma.note.findMany({ where: { ownerId: sub } }));
}
";
    let mut found = subjects("owners", text);
    found.sort();
    assert_eq!(
        found,
        [
            "GET",
            "NotesController.clear",
            "NotesController.clear#2",
            "NotesController.list"
        ]
    );
}
