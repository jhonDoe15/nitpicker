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

const { tester, typed } = namedErrorProject('nitpicker-lasting-owners-', 'keptPerKey');

const LOADER = `return (id: string) => { ${HIT} ${STORE} };`;
const OPERATION_TYPES =
  'declare class CancellationToken { cancelled: boolean }\ntype Input = { signal: AbortSignal; deadline: number; name: string };\n';
const givenTo = (parameters: string) =>
  `${OPERATION_TYPES}${inClass('private readonly users', 'users', `constructor(${parameters}) {}`)}`;
const scoped = (scope: string) =>
  `declare function Injectable(options: object): ClassDecorator;\ndeclare const Scope: { Operation: 1; REQUEST: 2; Singleton: 3 };\n${inClass('private readonly users', 'users').replace('export class', `@Injectable({ scope: ${scope} })\nexport class`)}`;
const heldBy = (owner: string) =>
  `${inClass('private readonly users', 'users')}\nexport class Page { ${owner} }`;
const withMethod = (method: string, rest: string) =>
  `${PRELUDE}export class Api { ${method} { const users = new Map<string, Promise<User>>(); ${LOADER} } ${rest} }`;
const storing = (value: string, before: string) =>
  inModule(`${HIT} const user = ${value}; users.set(id, user); return user;`, before);

const ONE_OPERATION = [
  inFactory(LOADER, '{ request }: { request: Request }'),
  inFactory(LOADER, 'requestContext: { id: string }'),
  inFactory(LOADER, 'reqCtx: { id: string } = { id: "" }'),
  inFactory(LOADER, 'options: { stop?: AbortSignal }'),
  givenTo('private readonly token: CancellationToken'),
  givenTo("private readonly input: Pick<Input, 'signal' | 'name'>"),
  scoped('Scope.Operation'),
  scoped('Scope.REQUEST'),
  `${heldBy('private readonly loader = new Users(); show(id: string) { return this.loader.load(id); }')}\nexport function handle(id: string) { return new Page().show(id); }`,
];

const MADE_BY_A_METHOD = [
  [
    'private reader()',
    'async show(ids: string[]) { const read = this.reader(); return Promise.all(ids.map(read)); }',
  ],
  [
    '#reader()',
    'async show(ids: string[]) { const read = this.#reader(); return Promise.all(ids.map(read)); }',
  ],
  [
    'private static reader()',
    'async show(ids: string[]) { return Promise.all(ids.map(Api.reader())); }',
  ],
].map(([method = '', caller = '']) => withMethod(method, caller));

const KEPT_FROM_A_METHOD = [
  withMethod('reader()', ''),
  withMethod('reader()', 'show(api: { reader(): void }) { api.reader(); }'),
  withMethod(
    'private reader()',
    'private readonly read = this.reader(); show(id: string) { return this.read(id); }',
  ),
  withMethod(
    'private static reader()',
    'static readonly read = Api.reader(); show(id: string) { return Api.read(id); }',
  ),
  withMethod(
    'private reader()',
    'private readonly read: (id: string) => Promise<User>; constructor() { this.read = this.reader(); } show(id: string) { return this.read(id); }',
  ),
  withMethod('reader()', '').replace('export class Api', 'export default class'),
];

const LASTING = [
  givenTo('private readonly token: string'),
  givenTo("private readonly input: Pick<Input, 'name'>"),
  givenTo('private readonly fetch: (request: Request) => Promise<User>'),
  givenTo('private readonly client: { send(signal: AbortSignal): Promise<User> }'),
  givenTo("private readonly kind: 'request' | 'response'"),
  scoped('Scope.Singleton'),
  heldBy(
    'private readonly loader = new Users(); show(id: string) { return this.loader.load(id); }',
  ),
  `${heldBy('static readonly loader = new Users();')}\nexport function open() { return new Page(); }`,
  `${heldBy('private readonly loader = new Users(); show(id: string) { return this.loader.load(id); }')}\nexport const page = new Page();`,
];

const CLOSED_ON_FAILURE = [
  inClass(
    'private readonly users',
    'users',
    'async first(id: string) { try { return await this.load(id); } catch (error) { this.close(); throw error; } } close() { this.users.clear(); }',
  ),
  inAsync(
    `${HIT} const user = fetchUser(id); users.set(id, user); try { return await user; } catch (error) { close(); throw error; }`,
    'function close() { users.clear(); }',
  ),
];

const CLOSED_APART = [
  inClass(
    'private readonly users',
    'users',
    'private readonly socket = { close() { report("closed"); } }; async first(id: string) { try { return await this.load(id); } catch (error) { this.socket.close(); throw error; } } close() { this.users.clear(); }',
  ),
  inClass(
    'private readonly users',
    'users',
    'async first(id: string) { await this.load(id); this.close(); } close() { this.users.clear(); }',
  ),
];

const OTHER_MAPS = [
  inModule(`${HIT} ${STORE}`).replace(
    'const users',
    "import { Map } from './expiring-map.js';\nconst users",
  ),
  `${inClass('private readonly users', 'users')}\nclass Map<K, V> { readonly held: [K, V][] = []; get(key: K): V | undefined { return this.held.find(([known]) => known === key)?.[1]; } set(key: K, value: V) { this.held.push([key, value]); } }`,
];

const QUIET =
  'async function quiet(id: string): Promise<User> { try { return await fetchUser(id); } catch { return { id }; } }';
const AWAITED_SAFELY = [
  'const job = quiet(id); await job; const found = await job; return { id: found.id };',
  'const job = quiet(id); const [found] = await Promise.all([job, job]); return { id: found.id };',
  'const name = readName(id); const got = await name; return { id: got };',
  'const got = await id; return { id: got };',
].map((body) =>
  storing('read(id)', `${QUIET}\nasync function read(id: string): Promise<User> { ${body} }`),
);

const AWAITED_AT_RISK = [
  'const job = fetchUser(id); await quiet(id); const found = await job; return { id: found.id };',
  'const given: unknown = started(id); await given; return { id };',
  'const [found] = await Promise.all([fetchUser(id), id]); return { id: found.id };',
].map((body) =>
  storing(
    'read(id)',
    `declare function started(id: string): unknown;\n${QUIET}\nasync function read(id: string): Promise<User> { ${body} }`,
  ),
);

const MANY = Array.from({ length: 300 }, (_, index) => String(index));
const QUIET_LOAD =
  '(id: string) { const cached = this.users.get(id); if (cached) { return cached; } const user = Promise.resolve({ id }); this.users.set(id, user); return user; }';
const MANY_STORES = [
  `${PRELUDE}export class Users { private readonly users = new Map<string, Promise<User>>(); ${MANY.map((name) => `load${name}${QUIET_LOAD}`).join(' ')} }`,
  inModule(
    `${HIT} ${MANY.map(() => 'users.set(id, Promise.resolve({ id }));').join(' ')} return users.get(id);`,
  ),
];

const HANDED_BY_A_CALL = inModule(
  'if (!all().has(id)) { all().set(id, fetchUser(id)); } return all().get(id)!;',
  'declare function all(): Map<string, Promise<User>>;',
);
const UNDECLARED =
  'export function load(id) { if (!known.has(id)) { known.set(id, fetchPage(id)); } return known.get(id); }';

tester.run('no-cached-rejection: how long the owner of a map lasts', rule, {
  valid: [
    ...[
      ...ONE_OPERATION,
      ...MADE_BY_A_METHOD,
      ...CLOSED_ON_FAILURE,
      ...OTHER_MAPS,
      ...AWAITED_SAFELY,
      ...MANY_STORES,
      HANDED_BY_A_CALL,
    ].map((code) => typed(code)),
    typed(UNDECLARED, undefined, 'js'),
  ],
  invalid: [
    ...[...LASTING, ...CLOSED_APART].map((code) => typed(code, 'this.users')),
    typed(inFactory(LOADER, '{ names, ...rest }: { names: string[]; size: number }'), 'users'),
    ...[...KEPT_FROM_A_METHOD, ...AWAITED_AT_RISK].map((code) => typed(code, 'users')),
  ],
});
