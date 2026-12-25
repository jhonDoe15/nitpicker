import { namedErrorProject } from '../../../../../test-support/projects/typed-ts-project.mts';
import {
  HIT,
  inAsync,
  inClass,
  inFactory,
  inModule,
  PRELUDE,
  STORE,
} from '../../../../../test-support/promises/kept-promise-cases.mts';
import { rule } from '../../no-cached-rejection.mts';

const { tester, typed } = namedErrorProject('nitpicker-keyed-forms-', 'keptPerKey');

const keeping = (value: string, before = '') =>
  inModule(`${HIT} const user = ${value}; users.set(id, user); return user;`, before);

const HIT_FORMS = [
  'let cached; cached = users.get(id); if (cached) { return cached; }',
  'const cached = users.get(id); if (cached !== void 0) { return cached; }',
  'const cached = users.get(id); if (!(cached === undefined)) { return cached; }',
  'const cached = users.get(id); if (null !== cached && undefined !== cached) { return cached; } if (undefined !== cached) { return cached; }',
].map((hit) => inModule(`${hit} ${STORE}`));

const DOUBLE_NEGATION = `const cached = users.get(id); if (!!cached) { return cached; } ${STORE}`;

const SERVED_FORMS = [
  'users.has(id) || users.set(id, fetchUser(id)); return users.get(id)!;',
  '!users.has(id) && users.set(id, fetchUser(id)); return users.get(id)!;',
  'let user: Promise<User> | undefined; if (!users.has(id)) { user = fetchUser(id); users.set(id, user); } return users.get(id)!;',
  'if (!users.has(id)) { users.set(id, fetchUser(id)); } return users.get(id) ?? Promise.resolve(undefined);',
  'if (!users.has(id)) { users.set(id, fetchUser(id)); } return id ? users.get(id)! : Promise.resolve(undefined);',
  'if (!users.has(id)) { users.set(id, fetchUser(id)); } return users.get(id)!.then((user) => user);',
].map((body) => inModule(body));

const FAILING_VALUES = [
  keeping('fetchUser(id).finally(() => report(id))'),
  keeping('id ? fetchUser(id) : Promise.resolve({ id })'),
  keeping('fetchUser(id).catch((error) => Promise.reject(error))'),
  keeping('fetchUser(id).then((found) => found, (error) => { throw error; })'),
  keeping('known(id) ?? fetchUser(id)', 'declare function known(id: string): undefined;'),
  keeping('fetchUser(id).catch((error) => { report(error); return Promise.reject(error); })'),
  keeping('Promise.resolve(id).then(async (found) => await fetchUser(found))'),
  keeping('client.load(id)', 'declare const client: { load(id: string): Promise<User> };'),
  keeping('read(id)', 'const read = async (id: string) => { return await fetchUser(id); };'),
  keeping(
    'read(id)',
    'async function read(id: string): Promise<User> { if (id === "") { return await read("0"); } return await fetchUser(id); }',
  ),
  keeping(
    'settle(fetchUser(id))',
    'async function settle(given: Promise<User>) { return await given; }',
  ),
  keeping(
    'last(id)',
    'declare function stream(id: string): AsyncIterable<User>;\nasync function last(id: string) { let found: User = { id }; for await (const user of stream(id)) { found = user; } return found; }',
  ),
];

const OWN_METHOD = `${PRELUDE}export class Users { private readonly users = new Map<string, Promise<User>>(); static { report("loaded"); } private async read(id: string) { return await fetchUser(id); } load(id: string) { const cached = this.users.get(id); if (cached) { return cached; } const user = this.read(id); this.users.set(id, user); return user; } }`;

const DISPOSE = `const cached = this.users.get(id); if (cached) { return cached; } const user = fetchUser(id); this.users.set(id, user); try { return await user; } finally { this.users.delete(id); }`;
const RELOAD = 'if (!user) { user = fetchUser(id); users.set(id, user); } return await user;';
const CAUGHT = 'const found = await user.catch(() => undefined);';
const retried = (test: string) =>
  inAsync(
    `let user = users.get(id); if (user) { ${CAUGHT} if (${test}) { user = undefined; } } ${RELOAD}`,
  );
const RETRIED = [
  retried('!found'),
  retried('found === undefined'),
  retried('found == null || known(found)'),
  retried('known(found) || !found'),
  retried('!(await user.catch(() => undefined))'),
];
const CLEARED_FOR_ANOTHER_REASON = [
  ...[
    'id',
    '!id',
    'found !== undefined',
    'id === undefined',
    'found === id',
    '!found && known(id)',
  ].map(retried),
  ...[
    'if (id) { user = undefined; }',
    'user = undefined;',
    `if (id) { const found = await user?.catch(() => undefined); if (!found) { user = undefined; } }`,
    `if (user) { ${CAUGHT} if (!found) { report(id); } else { user = undefined; } }`,
    `switch (id) { case '1': if (user) { ${CAUGHT} if (!found) { user = undefined; } } }`,
  ].map((cleared) => inAsync(`let user = users.get(id); ${cleared} ${RELOAD}`)),
  inAsync(
    `let user = users.get(id); if (!user) { user = fetchUser(id); users.set(id, user); } ${CAUGHT} if (!found) { user = undefined; } return await user;`,
  ),
];
const REMOVED_WHERE_STORED = [
  inClass('private readonly users', 'users').replace(
    /load\(id: string\) \{.*\} {2}\}$/u,
    `async dispose(id: string) { ${DISPOSE} } }`,
  ),
  inAsync(
    `${HIT} const user = fetchUser(id); users.set(id, user); return user;`,
    'export async function closeUser(id: string) { const cached = users.get(id); if (cached) { return cached; } const user = fetchUser(id); users.set(id, user); try { return await user; } finally { users.delete(id); } }',
  ),
];

const SILENT_HITS = [
  inModule(`const cached = users.get(id); if (cached && id !== 'new') { return cached; } ${STORE}`),
  inModule(`const cached = users.get(id); if (id === 'first') { return cached; } ${STORE}`),
  inModule(`const cached = users.get(id); if (cached! > undefined!) { return cached; } ${STORE}`),
  inModule(`const cached = users.get(id); if (cached === -1) { return cached; } ${STORE}`),
  inModule(
    'if (!users.has(id)) { users.set(id, fetchUser(id)); } return users.get(id)!.finally();',
  ),
];

const SILENT_VALUES = [
  keeping('started.user', "const started: { user: Promise<User> } = { user: fetchUser('first') };"),
  keeping('fetchUser(id).catch(report)'),
];

const SILENT_MAPS = [
  `${PRELUDE}type Held = { users: Map<string, Promise<User>> };\nexport function load(held: Held, id: string) { const cached = held.users.get(id); if (cached) { return cached; } const user = fetchUser(id); held.users.set(id, user); return user; }`,
  `${PRELUDE}export class Users { constructor(private readonly users: Map<string, Promise<User>>) {} load(id: string) { const cached = this.users.get(id); if (cached) { return cached; } const user = fetchUser(id); this.users.set(id, user); return user; } }`,
  `${PRELUDE}let users: Map<string, Promise<User>>;\nexport function open() { users = new Map(); }\nexport function load(id: string) { ${HIT} ${STORE} }`,
];

const UNTYPED = ['fetchPage(url)', 'firstPage'].map(
  (value) =>
    `const pages = new Map();\nexport function load(url) { if (!pages.has(url)) { const page = ${value}; pages.set(url, page); } return pages.get(url); }\nexport function first(url) { if (!pages.has(url)) { pages.set(url, ${value}); } return pages.get(url); }`,
);

const UNNAMED_MAKERS = [
  inFactory(`function load(id: string) { ${HIT} ${STORE} } return { ...{ size: 1 }, load };`),
  inFactory(`return (id: string) => { ${HIT} ${STORE} };`, '{ names }: { names: string[] }'),
  inFactory(`return (id: string) => { ${HIT} ${STORE} };`).replace(
    'export function createLoader',
    'export default function',
  ),
];

tester.run('no-cached-rejection: other forms of one promise per key', rule, {
  valid: [
    ...[...REMOVED_WHERE_STORED, ...RETRIED, ...SILENT_HITS, ...SILENT_VALUES, ...SILENT_MAPS].map(
      (code) => typed(code),
    ),
    ...UNTYPED.map((code) => typed(code, undefined, 'js')),
  ],
  invalid: [
    ...[
      inModule(DOUBLE_NEGATION),
      ...HIT_FORMS,
      ...SERVED_FORMS,
      ...FAILING_VALUES,
      ...CLEARED_FOR_ANOTHER_REASON,
      ...UNNAMED_MAKERS,
    ].map((code) => typed(code, 'users')),
    typed(
      inAsync(`${HIT} const user = fetchUser(id); users.set(id, user); return await user;`),
      'users',
    ),
    typed(OWN_METHOD, 'this.users'),
    typed(
      inClass('private readonly users', 'users').replace(
        'export class Users',
        'export default class',
      ),
      'this.users',
    ),
  ],
});
