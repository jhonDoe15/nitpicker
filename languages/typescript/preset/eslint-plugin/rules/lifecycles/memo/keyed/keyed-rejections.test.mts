import { namedErrorProject } from '../../../../test-support/projects/typed-ts-project.mts';
import { rule } from '../no-cached-rejection.mts';

const { tester, typed } = namedErrorProject('nitpicker-keyed-rejection-', 'keptPerKey');

const PRELUDE = `type User = { id: string };
declare function fetchUser(id: string): Promise<User>;
declare function readName(id: string): string;
declare function report(error: unknown): void;
`;
const MODULE_MAP = `${PRELUDE}const users = new Map<string, Promise<User>>();\n`;

const STORE = 'const user = fetchUser(id); users.set(id, user); return user;';
const HIT = 'const cached = users.get(id); if (cached !== undefined) { return cached; }';

const inModule = (body: string, before = '') =>
  `${MODULE_MAP}${before}\nexport function load(id: string): Promise<User | undefined> { ${body} }`;
const inAsync = (body: string, before = '') =>
  `${MODULE_MAP}${before}\nexport async function load(id: string): Promise<User | undefined> { ${body} }`;
const inFactory = (body: string, parameters = '') =>
  `${PRELUDE}export function createLoader(${parameters}) { const users = new Map<string, Promise<User>>(); ${body} }`;
const inClass = (field: string, name: string, extra = '') =>
  `${PRELUDE}export class Users { ${field} = new Map<string, Promise<User>>(); load(id: string) { const cached = this.${name}.get(id); if (cached) { return cached; } const user = fetchUser(id); this.${name}.set(id, user); return user; } ${extra} }`;
const storing = (value: string, before = '') =>
  inModule(`${HIT} const user = ${value}; users.set(id, user); return user;`, before);

const FORGOTTEN_ON_FAILURE = [
  inModule(
    `${HIT} const user = fetchUser(id); users.set(id, user); user.catch(() => { users.delete(id); }); return user;`,
  ),
  inModule(
    `${HIT} const user = fetchUser(id).catch((error) => { users.delete(id); throw error; }); users.set(id, user); return user;`,
  ),
  inAsync(
    `${HIT} const user = fetchUser(id); users.set(id, user); try { return await user; } catch (error) { users.delete(id); throw error; }`,
  ),
  inAsync(
    `${HIT} const user = fetchUser(id); users.set(id, user); try { return await user; } finally { users.delete(id); }`,
  ),
  inModule(
    `${HIT} const user = fetchUser(id); users.set(id, user); user.catch(() => forget(id)); return user;`,
    'function forget(id: string) { users.delete(id); }',
  ),
  inClass(
    'private readonly users',
    'users',
    'async first(id: string) { try { return await this.load(id); } catch (error) { this.users.delete(id); throw error; } }',
  ),
  inModule(
    `${HIT} const user = fetchUser(id); users.set(id, user); user.catch(() => { users.set(id, fetchUser(id)); }); return user;`,
  ),
];

const SETTLED_VALUES = [
  `${PRELUDE}const users = new Map<string, User>();\nexport async function load(id: string) { ${HIT} const user = await fetchUser(id); users.set(id, user); return user; }`,
  `${PRELUDE}const users = new Map<string, User>();\nexport function load(id: string) { const cached = users.get(id); if (cached) { return Promise.resolve(cached); } return fetchUser(id).then((user) => { users.set(id, user); return user; }); }`,
  `${PRELUDE}const names = new Map<string, string>();\nexport function load(id: string) { const cached = names.get(id); if (cached !== undefined) { return cached; } const name = readName(id); names.set(id, name); return name; }`,
];

const EXPIRING = [
  inModule(
    `${HIT} const user = fetchUser(id); users.set(id, user); setTimeout(() => users.delete(id), 1000); return user;`,
    'declare function setTimeout(run: () => void, ms: number): number;',
  ),
  inModule(`${HIT} if (users.size > 100) { users.clear(); } ${STORE}`),
  inModule(
    `const cached = users.get(id); if (cached && !isStale(id)) { return cached; } ${STORE}`,
    'declare function isStale(id: string): boolean;',
  ),
  inModule(
    `let user = users.get(id); if (!user || isStale(id)) { user = fetchUser(id); users.set(id, user); } return user;`,
    'declare function isStale(id: string): boolean;',
  ),
  inModule(`${HIT} ${STORE}`, 'export function reset() { users.clear(); }'),
  inClass('private users', 'users', 'reset() { this.users = new Map(); }'),
  `${PRELUDE}declare class ExpiringMap<K, V> { constructor(ms: number); get(key: K): V | undefined; set(key: K, value: V): void; }\nconst users = new ExpiringMap<string, Promise<User>>(1000);\nexport function load(id: string) { ${HIT} ${STORE} }`,
];

const NEVER_FAILING = [
  storing('fetchUser(id).catch(() => undefined)'),
  storing('fetchUser(id).then((user) => user, () => undefined)'),
  storing('fetchUser(id).catch(report)'),
  storing('new Promise<User>((resolve) => { resolve({ id }); })'),
  storing('Promise.resolve({ id })'),
  storing('(async () => { try { return await fetchUser(id); } catch { return undefined; } })()'),
  storing(
    'readQuietly(id)',
    'async function readQuietly(id: string) { const key = id.trim(); try { return await fetchUser(key); } catch (error) { report(error); } return undefined; }',
  ),
  storing(
    '(async () => { const found = await fetchUser(id).catch(() => undefined); return found ? { id: found.id.trim() } : undefined; })()',
  ),
  storing('named(id)', 'async function named(id: string) { return { id }; }'),
  `${PRELUDE}const users = new Map();\nexport class Users { load(id: string) { ${HIT} const user = this.read(id); users.set(id, user); return user; } private async read(id: string) { try { return await fetchUser(id); } catch { return undefined; } } }`,
].map((code) =>
  code.replace('Map<string, Promise<User>>', 'Map<string, Promise<User | undefined>>'),
);

const FAILS_THE_SAME_AGAIN = [
  "subtle.importKey('raw', secret)",
  'readKey(secret)',
  'Promise.resolve().then(() => crypto.subtle.digest(secret))',
  "Promise.all([subtle.digest(secret), subtle.importKey('raw', secret)]).then(([key]) => key)",
].map(
  (value) =>
    `type Subtle = { importKey(form: string, secret: string): Promise<string>; digest(secret: string): Promise<string> };\ndeclare const crypto: { subtle: Subtle };\nconst { subtle } = crypto;\nasync function readKey(secret: string) { const key = await crypto.subtle.importKey('raw', secret); return key.trim(); }\nconst keys = new Map<string, Promise<string>>();\nexport function load(secret: string) { let key = keys.get(secret); if (!key) { key = ${value}; keys.set(secret, key); } return key; }`,
);

const MEANT_TO_BE_REMEMBERED = [
  inModule(
    `${HIT} const user = fetchUser(id); users.set(id, user); user.catch(() => { failed.add(id); }); return user;`,
    'const failed = new Set<string>();',
  ),
  inModule(
    `${HIT} const user = fetchUser(id); user.catch(() => undefined); users.set(id, user); return user;`,
  ),
  `${PRELUDE}const failures = new Map<string, Promise<User>>();\nexport function load(id: string) { const cached = failures.get(id); if (cached) { return cached; } const user = fetchUser(id); failures.set(id, user); return user; }`,
  `const modules = new Map<string, Promise<unknown>>();\nexport function load(name: string) { let loaded = modules.get(name); if (!loaded) { loaded = import(name); modules.set(name, loaded); } return loaded; }`,
  `const modules = new Map<string, Promise<unknown>>();\nasync function open(name: string) { const loaded = await import(name); return loaded.start; }\nexport function load(name: string) { let loaded = modules.get(name); if (!loaded) { loaded = open(name); modules.set(name, loaded); } return loaded; }`,
  `type Icon = { default: string };\nconst loaders: Record<string, () => Promise<Icon>> = {};\nconst icons = new Map<string, Promise<string>>();\nexport function load(name: string) { let icon = icons.get(name); if (!icon) { icon = loaders[name]!().then((module) => module.default); icons.set(name, icon); } return icon; }`,
];

const LIVES_FOR_ONE_CALL = [
  `${PRELUDE}export async function loadAll(ids: string[]) { const users = new Map<string, Promise<User>>(); const load = (id: string) => { ${HIT} ${STORE} }; for (const id of ids) { await load(id); } }`,
  `${PRELUDE}export async function loadAll(ids: string[]) { const users = new Map<string, Promise<User>>(); const found: User[] = []; for (const id of ids) { let user = users.get(id); if (!user) { user = fetchUser(id); users.set(id, user); } found.push(await user); } return found; }`,
  `${PRELUDE}function createLoader() { const users = new Map<string, Promise<User>>(); return (id: string) => { ${HIT} ${STORE} }; }\nexport function handle(id: string) { return createLoader()(id); }`,
  `${PRELUDE}export function useLoader() { const users = new Map<string, Promise<User>>(); return (id: string) => { ${HIT} ${STORE} }; }`,
  inFactory(
    `return (id: string) => { ${HIT} ${STORE} };`,
    'context: { signal: AbortSignal }, names: string[]',
  ),
  inFactory(
    `return { load(id: string) { ${HIT} ${STORE} } };`,
    'names: string[], deadline: number',
  ),
  inClass('readonly #users', '#users', 'constructor(private readonly request: Request) {}'),
  `${inClass('private readonly users', 'users')}\nexport async function describe(id: string) { const users = new Users(); return [await users.load(id), await users.load(id)]; }`,
  `${inClass('private readonly users', 'users').replace('export class Users', 'const Users = class')};\nexport function describe(id: string) { return new Users().load(id); }`,
];

const SEEN_BY_OTHER_CODE = [
  inModule(`${HIT} ${STORE}`, 'export { users };'),
  inModule(`${HIT} ${STORE}`).replace('const users', 'export const users'),
  inModule(`${HIT} ${STORE}`, 'declare function evict(map: unknown): void; evict(users);'),
  inClass('readonly users', 'users'),
  inClass('protected readonly users', 'users'),
  inClass('private readonly users', 'users', 'all() { return this.users; }'),
  inClass('private readonly users', 'users', 'drop() { const { users } = this; users.clear(); }'),
];

const NOT_REUSED = [
  inModule(STORE),
  inModule(`${HIT} return fetchUser(id);`),
  inModule(`const cached = users.get(id); if (cached) { report(cached); } ${STORE}`),
  inAsync(`const last = users.get(id); if (last) { await last; } ${STORE}`),
  inModule(
    'const next = (users.get(id) ?? Promise.resolve({ id })).then(() => fetchUser(id)); users.set(id, next); return next;',
  ),
  inModule(`const cached = users.get("first"); if (cached) { return cached; } ${STORE}`),
];

const MODULE_FORMS = [
  `${HIT} ${STORE}`,
  `if (users.has(id)) { return users.get(id)!; } ${STORE}`,
  'if (!users.has(id)) { users.set(id, fetchUser(id)); } return users.get(id)!;',
  'let user = users.get(id); if (!user) { user = fetchUser(id); users.set(id, user); } return user;',
  'let user = users.get(id); if (user == null) { users.set(id, (user = fetchUser(id))); } return user;',
  'const cached = users.get(id); if (cached) { return cached; } else { const user = fetchUser(id); users.set(id, user); return user; }',
  `${HIT} const user = fetchUser(id).then((found) => ({ ...found })); users.set(id, user); return user;`,
  `${HIT} const user = fetchUser(id).catch((error) => { throw new Error("no user", { cause: error }); }); users.set(id, user); return user;`,
  `${HIT} const user = (async () => { const found = await fetchUser(id); return found; })(); users.set(id, user); return user;`,
  `${HIT} const user = Promise.all([fetchUser(id), Promise.resolve(id)]).then(([found]) => found); users.set(id, user); return user;`,
  `${HIT} const user = new Promise<User>((resolve, reject) => { fetchUser(id).then(resolve, reject); }); users.set(id, user); return user;`,
];

const TIMES = Array.from({ length: 40 }, (_, index) => index);
const CALLS = Array.from({ length: 200 }, (_, index) => index);
const DOUBLED_PATHS = [
  inModule(
    `${HIT} let user = fetchUser(id); ${TIMES.map((time) => `if (id === "${time}") { user = user.then((found) => ({ ...found })); }`).join(' ')} users.set(id, user); return user;`,
  ),
  inModule(
    `${HIT} const user = step${CALLS.length}(id); users.set(id, user); return user;`,
    `async function step0(id: string) { return await fetchUser(id); }\n${CALLS.map((call) => `async function step${call + 1}(id: string) { if (id) { return await step${call}(id); } return await step${call}(id); }`).join('\n')}`,
  ),
  inModule(
    `${HIT} ${TIMES.concat(CALLS)
      .map((key) => `users.set("${key}", fetchUser("${key}"));`)
      .join(' ')} ${STORE}`,
  ),
];

tester.run('no-cached-rejection with one promise per key', rule, {
  valid: [
    ...FORGOTTEN_ON_FAILURE,
    ...SETTLED_VALUES,
    ...EXPIRING,
    ...NEVER_FAILING,
    ...FAILS_THE_SAME_AGAIN,
    ...MEANT_TO_BE_REMEMBERED,
    ...LIVES_FOR_ONE_CALL,
    ...SEEN_BY_OTHER_CODE,
    ...NOT_REUSED,
  ].map((code) => typed(code)),
  invalid: [
    ...DOUBLED_PATHS.map((code) => typed(code, 'users')),
    ...MODULE_FORMS.map((body) => typed(inModule(body), 'users')),
    typed(
      inAsync(
        'let user = users.get(id); if (!user) { user = fetchUser(id); users.set(id, user); } return await user;',
      ),
      'users',
    ),
    typed(
      inAsync(
        'let user = users.get(id); if (!user) { user = fetchUser(id); users.set(id, user); } const found = await user; return found;',
      ),
      'users',
    ),
    typed(
      inModule(`${HIT} ${STORE}`, 'export function resetUsersForTests() { users.clear(); }'),
      'users',
    ),
    typed(
      inFactory(
        `return (id: string) => { ${HIT} const user = fetchOne(id); users.set(id, user); return user; };`,
        'fetchOne: (id: string) => Promise<User>',
      ),
      'users',
    ),
    typed(inFactory(`function load(id: string) { ${HIT} ${STORE} } return { load };`), 'users'),
    typed(inFactory(`return { load(id: string) { ${HIT} ${STORE} } };`), 'users'),
    typed(inClass('private readonly users', 'users'), 'this.users'),
    typed(inClass('readonly #users', '#users'), 'this.#users'),
    typed(
      inClass(
        'private readonly users: Map<string, Promise<User>>; private readonly names',
        'users',
        'constructor() { this.users = new Map(); }',
      ).replace('names = new Map<string, Promise<User>>()', 'names = 1'),
      'this.users',
    ),
    typed(
      `${inClass('private readonly users', 'users')}\nexport const shared = new Users();`,
      'this.users',
    ),
    typed(inClass('private users', 'users', 'close() { this.users.clear(); }'), 'this.users'),
    typed(
      'const pages = new Map();\nasync function read(url) { const answer = await fetchPage(url); return answer.text(); }\nexport function load(url) { if (!pages.has(url)) { pages.set(url, read(url)); } return pages.get(url); }',
      'pages',
      'js',
    ),
  ],
});
