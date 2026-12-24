import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { ormProject } from '../../test-support/projects/orm-project.mts';
import { rule } from './no-optional-orm-filter.mts';

const NAME = 'no-optional-orm-filter';
const APP = [
  "import type { Repository } from 'typeorm';",
  "import type { MongoRepository } from 'typeorm/repository/MongoRepository';",
  "import type { User } from './entities';",
  'type Rows = Promise<{ id: string; ownerId?: string }[]>;',
  'interface Model {',
  '  findFirst(args: object): Rows; findMany(args?: object): Rows; count(args: object): Promise<number>;',
  '  deleteMany(args: object): Rows; updateMany(args: object): Rows; findUnique(args: object): Rows;',
  '}',
  'export interface Client { $queryRaw(sql: string): Promise<unknown>; post: Model }',
  'export declare const db: Client & { $transaction<T>(work: (tx: Client) => Promise<T>): Promise<T> };',
  'export declare const search: { post: Model };',
  'export declare const users: Repository<User>;',
  'export declare const events: MongoRepository<User>;',
  'export type Session = { user?: { id?: string; email: string } };',
  'export declare function getSession(): Promise<Session | null>;',
  'export declare function currentUserId(): Promise<string | null>;',
  'export declare function load(id: string): Promise<{ ref?: string; email?: string }>;',
  'export declare const pinnedId: string | undefined;',
  'export declare function ownerScope(): string | undefined;',
  'export declare function ensureId(session: Session | null): void;',
  'export declare function redirectTo(to: { href: string }): never;',
  'export declare const nav: { leave: typeof redirectTo };',
  'export declare function hasAccess(user: object | null | undefined): boolean;',
  'export declare function checkoutCart(session: Session | null): void;',
  'export declare function log(text: unknown): void;',
  'export declare function signedIn(): Promise<{ data: { user?: { id?: string } }; error: Error | null }>;',
  'export interface Context { req: { valid(from: string): { id?: string }; param(name: string): string | undefined } }',
  'export interface Request {',
  '  user?: { id: string }; query: { id?: string }; get(name: string): string | undefined;',
  '}',
].join('\n');
const HEADER = [
  "import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';",
  "import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';",
  "import type { Client, Context, Request, Session } from './app';",
  '',
].join('\n');
const SESSION = 'const session = await getSession();';
const BY_USER = 'where: { userId: session?.user?.id }';
const MARKED = /«([^»]*)»/gu;

type Options = Omit<NonNullable<Parameters<typeof ormProject>[1]>, 'files'>;

function withHeader(code: string) {
  return `${HEADER}${code.startsWith('export') ? code : `export async function f() { ${code} }`}\n`;
}

function project(name: string, options: Options = {}, files: Record<string, string> = {}) {
  const orm = ormProject(`optional-filter-${name}`, {
    ...options,
    files: { 'app.ts': APP, ...files },
  });
  return {
    root: orm.root,
    valid(codes: readonly string[]) {
      return codes.map((code) => orm.typed(withHeader(code)));
    },
    invalid(codes: readonly string[]) {
      return codes.map((code) => {
        const marked = withHeader(code);
        const errors = [...marked.matchAll(MARKED)].map((match, index) => {
          const before = marked.slice(0, match.index);
          const line = before.split('\n').length;
          const column = before.length - before.lastIndexOf('\n') - 2 * index;
          return { messageId: 'optional' as const, line, column };
        });
        return { ...orm.typed(marked.replaceAll(MARKED, '$1')), errors };
      });
    },
    run(cases: { readonly valid?: readonly string[]; readonly invalid?: readonly string[] }) {
      orm.tester.run(NAME, rule, {
        valid: this.valid(cases.valid ?? []),
        invalid: this.invalid(cases.invalid ?? []),
      });
    },
  };
}

function write(root: string, name: string, content: string) {
  mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
  writeFileSync(path.join(root, name), content);
}

const main = project('main');
write(
  main.root,
  'node_modules/typeorm/repository/MongoRepository.d.ts',
  'export declare class MongoRepository<T> { findOne(options: object): Promise<T | null>; }\n',
);
main.run({
  valid: [
    `${SESSION} if (!session?.user?.id) return; await db.post.deleteMany({ where: { userId: session.user.id } });`,
    `${SESSION} const userId = session?.user?.id; if (!userId) return; await db.post.findFirst({ where: { userId } });`,
    `${SESSION} const email = session?.user?.email; if (!session?.user) return; await db.post.findFirst({ where: { email } });`,
    `${SESSION} if (!session?.user?.id) return; await db.$transaction(async (tx) => tx.post.deleteMany({ where: { userId: session.user?.id } }));`,
    `${SESSION} await (session?.user?.id ? db.$transaction((tx) => tx.post.findFirst({ where: { userId: session.user?.id } })) : null);`,
    `${SESSION} await (session?.user?.id && db.$transaction((tx) => tx.post.findFirst({ where: { userId: session.user?.id } })));`,
    `${SESSION} ensureId(session); await db.post.deleteMany({ ${BY_USER} });`,
    `${SESSION} await db.post.findUnique({ ${BY_USER} });`,
    `${SESSION} await search.post.findFirst({ ${BY_USER} });`,
    `${SESSION} await db.post.findFirst({ where: { OR: [{ userId: session?.user?.id }], NOT: { userId: session?.user?.id } } });`,
    `${SESSION} await db.post.findFirst({ where: { userId: session?.user?.id ?? '' } });`,
    `${SESSION} await db.post.findFirst({ where: { userId: session?.user?.id ? session.user.id : undefined } });`,
    `${SESSION} await db.post.findFirst({ where: { userId: undefined, id: 'a' }, select: { id: true } });`,
    `${SESSION} await db.post.findFirst({ where: { ['id' + 1]: session?.user?.id } });`,
    `${SESSION} await events.findOne({ ${BY_USER} });`,
    'const { ref } = await load("a"); await db.post.findMany({ where: { ref } });',
    'await db.post.findFirst({ where: { userId: ownerScope() } });',
    'await db.post.findMany(); await db.post.findFirst({ select: { id: true } });',
    'let id: string | undefined; await db.post.deleteMany({ where: { id } });',
    'const ids: (string | undefined)[] = []; await db.post.deleteMany({ where: { id: ids[0] } });',
    'export function f(id?: string) { return db.post.findMany({ where: { userId: id } }); }',
    'export function f(id: string, userId?: string) { return db.post.findFirst({ where: { id, userId } }); }',
    'export function f(req: Request) { return db.post.findFirst({ where: { userId: req.user?.id } }); }',
    'export function f(req: Request) { const id = String(req.query.id) || req.get("id"); return db.post.findMany({ where: { id } }); }',
    'export function f(where: object) { return db.post.deleteMany({ where }); }',
    'export function f(where: object) { return db.post.deleteMany({ where: { ...where } }); }',
    'const id = ((((((((((((((pinnedId)))))))))))))); await db.post.deleteMany({ where: { id } });',
    'export class Posts { id?: string; one() { return db.post.findFirst({ where: { id: this.id, ref: "a" } }); } }',
  ],
  invalid: [
    `${SESSION} await db.post.findFirst({ where: { userId: «session?.user?.id» } });`,
    `${SESSION} await db.post.updateMany({ data: {}, where: { id: 'a', userId: «session?.user?.id» } });`,
    `${SESSION} await db.post.findMany({ where: { author: { is: { id: «session?.user?.id» } } } });`,
    `${SESSION} const userId = session?.user?.id; await db.post.count({ where: { «userId» } });`,
    `${SESSION} const userId = session?.user?.id; await db.post.count({ where: { userId: { equals: «userId» } } });`,
    `${SESSION} const where = { userId: «session?.user?.id» }; await db.post.deleteMany({ where });`,
    `${SESSION} const where: { userId?: string } = {}; where.userId = «session?.user?.id»; await db.post.deleteMany({ where });`,
    `${SESSION} await db.$transaction((tx) => tx.post.deleteMany({ where: { userId: «session?.user?.id» } }));`,
    `${SESSION} await users.findOne({ where: { email: «session?.user?.email» } });`,
    `${SESSION} await users.findOneBy({ email: «session?.user?.email» });`,
    'const uid = await currentUserId(); await db.post.findMany({ where: { userId: «uid ?? undefined» } });',
    'const { ref } = await load("a"); await db.post.deleteMany({ where: { «ref» } });',
    'const rows = await db.post.findMany(); for (const row of rows) { await db.post.deleteMany({ where: { id: «row.ownerId» } }); }',
    'export function f(id?: string) { return db.post.deleteMany({ where: { «id» } }); }',
    'export function f(req: Request) { return db.post.findFirst({ where: { id: «req.query.id» } }); }',
    'export async function f(req: Request) { return db.post.updateMany({ data: {}, where: { id: «req.get("id")» } }); }',
    'await db.post.deleteMany({ where: { id: «pinnedId» } });',
    'export class Posts { id?: string; one() { return db.post.findFirst({ where: { id: «this.id» } }); } }',
    'export const shared = { id: «pinnedId» }; export function f() { return db.post.deleteMany({ where: shared }); }',
    'export const done = db.post.deleteMany({ where: { id: «pinnedId» } });',
    `${SESSION} if (session) { await load('a'); } const userId = session?.user?.id; await db.post.count({ where: { «userId» } });`,
    'const row = await load("a"); await db.post.deleteMany({ where: { id: «(row as { ref?: string; aVeryLongAnnotationForThisRow?: string }).ref» } });',
  ],
});

const DELETE_OWN = 'await db.post.deleteMany({ where: { userId } });';
const OWN_ID = 'const userId = session?.user?.id;';

project('guards').run({
  valid: [
    'export {}; const id = pinnedId; if (!id) { throw new Error("no id"); } export async function f() { await db.post.deleteMany({ where: { id } }); }',
    `const { leave } = nav; ${SESSION} ${OWN_ID} if (!userId) { leave({ href: '/' }); } ${DELETE_OWN}`,
    `${SESSION} ${OWN_ID} if (!userId) await redirectTo({ href: '/' }); ${DELETE_OWN}`,
    'export class Job { id?: string; run() { if (!this.id) throw new Error("no id"); return db.$transaction((tx) => tx.post.deleteMany({ where: { id: this.id } })); } }',
    `${SESSION} if (!hasAccess(session?.user)) return; await db.post.deleteMany({ ${BY_USER} });`,
    `${SESSION} const ok = Boolean(session?.user?.id); if (!ok) return; await db.post.deleteMany({ ${BY_USER} });`,
    `${SESSION} const missing = !session?.user?.id; if (missing) return; await db.post.deleteMany({ ${BY_USER} });`,
    `${SESSION} const user = session?.user; const userId = user?.id; if (!session?.user?.id) return; ${DELETE_OWN}`,
    `${SESSION} const { id: userId } = session?.user ?? {}; if (!session?.user?.id) return; ${DELETE_OWN}`,
    'const { data: { user }, error } = await signedIn(); if (error) throw error; await db.post.deleteMany({ where: { userId: user?.id } });',
    `${SESSION} const where = { userId: session?.user?.id }; if (!where.userId) return; await db.post.deleteMany({ where });`,
    `${SESSION} const where = { userId: session?.user?.id }; if (!session?.user?.id) return; await db.post.deleteMany({ where });`,
    'const rows = await db.post.findMany(); await Promise.all(rows.filter((row) => row.ownerId).map((row) => db.post.deleteMany({ where: { id: row.ownerId } })));',
    'const rows = await db.post.findMany(); const owned = rows.filter((row) => row.ownerId); for (const { ownerId } of owned) await db.post.deleteMany({ where: { id: ownerId } });',
    'const rows = await db.post.findMany(); for (const row of rows.filter((each) => each.ownerId)) await db.post.deleteMany({ where: { id: row.ownerId } });',
    `${SESSION} for (const id of ['a']) { if (!session?.user?.id) continue; await db.$transaction((tx) => tx.post.deleteMany({ where: { id, userId: session?.user?.id } })); }`,
  ],
  invalid: [
    `${SESSION} checkoutCart(session); await db.post.deleteMany({ where: { userId: «session?.user?.id» } });`,
    `${SESSION} log(['a'].map((each) => (session?.user?.id ? each : ''))); await db.post.deleteMany({ where: { userId: «session?.user?.id» } });`,
    `${SESSION} ${OWN_ID} if (userId) { log(userId); } await db.post.deleteMany({ where: { «userId» } });`,
    `${SESSION} ${OWN_ID} if (userId) log('a'); else log('b'); await db.post.deleteMany({ where: { «userId» } });`,
    `${SESSION} await db.post.deleteMany({ where: { userId: «session?.user?.id» } }); if (!session?.user?.id) return;`,
    'const rows = await db.post.findMany(); await Promise.all(rows.map((row) => db.post.deleteMany({ where: { id: «row.ownerId» } })));',
    `${SESSION} (() => log('a'))(); if (!session) { (() => log('b'))(); } await db.post.deleteMany({ where: { userId: «session?.user?.id» } });`,
    `${SESSION} if (!session?.user?.id) { const text = 'a'; } await db.post.deleteMany({ where: { userId: «session?.user?.id» } });`,
    'const rows = await db.post.findMany(); const [first] = rows; if (!first) return; await db.post.deleteMany({ where: { id: «first.ownerId» } });',
    'const a = await load("a"); const b = a; const c = b; const d = c; const e = d; const last = e; if (!a.ref) return; await db.post.deleteMany({ where: { ref: «last.ref» } });',
    'const { ref } = await load("a"); const { email } = await load("b"); if (!email) return; await db.post.deleteMany({ where: { «ref» } });',
  ],
});

project('origins', {}, { 'globals.d.ts': 'declare const PINNED: string | undefined;' }).run({
  valid: [
    'let rows: { ownerId?: string }[]; rows = await db.post.findMany(); for (const row of rows) await db.post.deleteMany({ where: { id: row.ownerId } });',
    'export {}; let id: string | undefined = pinnedId; export function clear() { id = undefined; } export function f() { return db.post.deleteMany({ where: { id } }); }',
    'export function f(c: Context) { const { id } = c.req.valid("query"); return db.post.findMany({ where: { userId: id } }); }',
    'export function f(c: Context) { return db.post.findMany({ where: { userId: c.req.param("id")?.trim() } }); }',
    'export function f(all: boolean, id: string) { return db.post.deleteMany({ where: { userId: (!all && id) || undefined } }); }',
    'export function f(all: boolean, id: string) { return db.post.deleteMany({ where: { userId: all ? void 0 : id } }); }',
    'export function f(role: string, id: string) { return db.post.deleteMany({ where: { userId: role === "a" ? id : role === "b" ? id : undefined } }); }',
    'export function f(all: boolean, id: string) { let userId: string | undefined = id; if (all) userId = undefined; return db.post.deleteMany({ where: { userId } }); }',
    'export async function f(all: boolean, req: Request) { const session = await getSession(); const userId = all ? req.query.id : session?.user?.id; return db.post.findMany({ where: { userId } }); }',
    'const row = await load("a"); const author = row; await db.post.findMany({ where: { id: author.ref } });',
    'const user = await load("a"); await db.post.findMany({ where: { ref: user.ref } });',
    'const a: string | undefined = b; const b: string | undefined = a; await db.post.deleteMany({ where: { id: b } });',
  ],
  invalid: [
    'await db.post.deleteMany({ where: { id: «PINNED» } });',
    'await db.post.deleteMany({ where: { id: «(() => pinnedId)()» } });',
    `${SESSION} await db.post.findMany({ where: { email: «session?.user?.email» } });`,
    `${SESSION} await db.post.deleteMany({ where: { userId: «session ? session.user?.id : pinnedId» } });`,
    'let id: string | undefined = pinnedId; id = id ?? pinnedId; await db.post.deleteMany({ where: { «id» } });',
    'export class Posts { constructor(private store: { read(): string | undefined }) {} one() { return db.post.deleteMany({ where: { id: «this.store.read()» } }); } }',
  ],
});

project('forms').run({
  valid: [
    'const where = Object.assign({}, { id: pinnedId }); await db.post.deleteMany({ where });',
    'await db.post.deleteMany({ where: Object.assign({}, { id: pinnedId }) });',
    'const where: { NOT?: object } = {}; where.NOT = { id: pinnedId }; await db.post.deleteMany({ where });',
  ],
  invalid: [
    `${SESSION} await db.post.deleteMany({ where: { AND: [{ userId: «session?.user?.id» }] } });`,
    `${SESSION} await db.post.deleteMany({ where: { userId: «session?.user?.id» } satisfies object });`,
    `${SESSION} const where = { userId: «session?.user?.id» } as const; await db.post.deleteMany({ where });`,
    'export function f(id?: string) { return db.post.deleteMany({ where: { ref: { equals: «id», mode: "insensitive" } } }); }',
    `${SESSION} await users.findAndCount({ where: { email: «session?.user?.email» } });`,
    `${SESSION} await users.findAndCountBy({ email: «session?.user?.email» });`,
  ],
});

project('typeorm-1', { typeormVersion: '1.0.0' }).run({
  valid: [`${SESSION} await users.findOne({ where: { email: session?.user?.email } });`],
});

project(
  'typeorm-setting',
  {},
  {
    'data-source.ts':
      'export const options = { invalidWhereValuesBehavior: { undefined: "throw" } };',
  },
).run({
  valid: [`${SESSION} await users.findOne({ where: { email: session?.user?.email } });`],
});

const STRICT_SCHEMA =
  'generator client {\n  provider = "prisma-client-js"\n  previewFeatures = ["strictUndefinedChecks"]\n}\n';

function schemaProject(name: string, files: Readonly<Record<string, string>>) {
  const made = project(name);
  for (const [file, content] of Object.entries(files)) {
    write(made.root, file, content);
  }
  return made;
}

const DROPPED = [`${SESSION} await db.post.findFirst({ where: { userId: «session?.user?.id» } });`];
const THROWN = [`${SESSION} await db.post.findFirst({ ${BY_USER} });`];
const NAMED = JSON.stringify({ prisma: { schema: 'data/model.prisma' } });
const NAMED_FOLDER = JSON.stringify({ prisma: { schema: 'data' } });

schemaProject('strict', { 'prisma/schema.prisma': STRICT_SCHEMA }).run({ valid: THROWN });
schemaProject('strict-nested', { 'prisma/models/main.prisma': STRICT_SCHEMA }).run({
  valid: THROWN,
});
schemaProject('strict-named', { 'package.json': NAMED, 'data/model.prisma': STRICT_SCHEMA }).run({
  valid: THROWN,
});
schemaProject('strict-folder', {
  'package.json': NAMED_FOLDER,
  'data/deep/model.prisma': STRICT_SCHEMA,
}).run({ valid: THROWN });
schemaProject('missing-folder', { 'package.json': NAMED_FOLDER }).run({ invalid: DROPPED });
schemaProject('not-strict', {
  'package.json': '{}',
  'prisma/schema.prisma': STRICT_SCHEMA.replace('  preview', '  // preview'),
}).run({ invalid: DROPPED });

const UNTYPED = {
  'app.ts': APP.replace(/^export declare const db: .*$/mu, 'export declare const db: any;'),
};
project('no-schema', {}, UNTYPED).run({ valid: THROWN });

const ungenerated = project('ungenerated', {}, UNTYPED);
write(ungenerated.root, 'prisma/schema.prisma', 'model Post {\n  id String @id\n}\n');
ungenerated.run({
  valid: [`${SESSION} await db.Post.count({ ${BY_USER} });`],
  invalid: DROPPED,
});
