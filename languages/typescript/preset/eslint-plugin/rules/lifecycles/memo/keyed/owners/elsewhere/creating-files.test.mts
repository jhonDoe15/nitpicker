import { typedIoProject } from '../../../../../../test-support/projects/typed-io-project.mts';
import {
  inClass,
  inFactory,
  HIT,
  PRELUDE,
  STORE,
} from '../../../../../../test-support/promises/kept-promise-cases.mts';
import { rule } from '../../../no-cached-rejection.mts';

type Case = {
  readonly title: string;
  readonly creates: string;
  readonly owner?: string;
  readonly inTest?: string;
};

const CLASS = inClass(
  'private readonly users',
  'users',
  'onLoad(listener: () => void) { listener(); }',
);
const FACTORY = inFactory(`return (id: string) => { ${HIT} ${STORE} };`);
const ARROW_FACTORY = FACTORY.replace('function createLoader()', 'const createLoader = () =>');
const METHOD = `${PRELUDE}export class Users { reader() { const users = new Map<string, Promise<User>>(); return (id: string) => { ${HIT} ${STORE} }; } }`;
const DECLARED = `declare function run(value: unknown): Promise<string[]>;
declare function register(value: unknown): void;
declare function wrap<T>(value: T): { value: T; load(id: string): Promise<unknown> };
declare function limit<T>(work: () => T): T;
declare function createServer(handler: unknown): { listen(): Promise<void>; close(): void };
declare class Worker { constructor(work: unknown); close(): void }
declare class Service { constructor(loader: unknown); start(): Promise<void>; login(): Promise<void> }
declare class Socket { onmessage?: () => void; addEventListener(name: string, listener: () => void): void }
declare const app: { register(value: unknown): Promise<void> };
declare const ids: string[];
declare const shared: { loader?: unknown };
declare const events: { on(name: string, listener: () => void): void };
`;

const SHORT_LIVED: readonly Case[] = [
  {
    title: 'a local that is only used',
    creates:
      'export async function show(id: string) { const loader = new Users(); return loader.load(id); }',
  },
  {
    title: 'a creation that is used at once',
    creates: 'export const show = (id: string) => new Users().load(id);',
  },
  {
    title: 'callbacks that run at once',
    creates:
      'export async function show() { const loader = new Users(); return Promise.all(ids.map((id) => loader.load(id))); }',
  },
  {
    title: 'a local helper',
    creates:
      'export async function show(id: string) { const loader = new Users(); const get = () => loader.load(id); function again() { return get(); } return (await again()).id; }',
  },
  {
    title: 'a local that another local holds',
    creates:
      'export async function show(id: string) { const loader = new Users(); const all = [wrap({ loader }), ...[wrap(loader!)]]; for (const each of all) { await each.load(id); } }',
  },
  {
    title: 'a list that takes it',
    creates:
      'export async function show(id: string) { const all: Users[] = []; all.push(new Users()); await all[0]?.load(id); }',
  },
  {
    title: 'an awaited call that takes it',
    creates:
      'export async function show() { const rows = await run(new Users()); return rows.length; }',
  },
  {
    title: 'a later assignment',
    creates:
      'export async function show(id: string, fresh: boolean) { let loader: Users | undefined; if (fresh) { loader = new Users(); } return `${String((await loader?.load(id))?.id)}`; }',
  },
  {
    title: 'a choice between two',
    creates:
      'export async function show(id: string, other?: Users) { const loader = other ?? (id ? new Users() : (new Users() as Users)); if (loader instanceof Users) { return loader.load(id); } return undefined; }',
  },
  {
    title: 'a field of a class made per call',
    creates:
      'class Page { private readonly loader = new Users(); show(id: string) { return this.loader.load(id); } }\nexport function show(id: string) { const page = new Page(); return page.show(id); }',
  },
  {
    title: 'a field set in the constructor of a class made per call',
    creates:
      'class Page { private readonly loader: Users; constructor() { this.loader = new Users(); } show(id: string) { return this.loader.load(id); } }\nexport function show(id: string) { return new Page().show(id); }',
  },
  {
    title: 'a function that returns it to a caller that keeps it local',
    creates:
      'function make() { return new Users(); }\nexport function show(id: string) { const loader = make(); return loader.load(id); }',
  },
  {
    title: 'a namespace import',
    creates:
      "import * as owners from 'OWNER';\nexport function show(id: string) { const loader: owners.Users = new owners.Users(); return loader.load(id); }",
  },
  {
    title: 'a default of a list of made things',
    creates:
      'export async function show(id: string) { const made = ids.map(() => new Users()); await made[0]?.load(id); }',
  },
  {
    title: 'an object made here that takes it',
    creates:
      'export async function show(id: string) { const page: { loader?: Users } = {}; page.loader = new Users(); return (await page.loader.load(id)).id; }',
  },
  {
    title: 'an async result',
    creates:
      'export async function show(id: string) { const loader = new Users(); return run(loader); }',
  },
  {
    title: 'work that is limited and awaited',
    creates:
      'export async function show() { const loader = new Users(); return Promise.all(ids.map((id) => limit(() => loader.load(id)))); }',
  },
  {
    title: 'a listener on itself',
    creates:
      'export async function show(id: string) { const loader = new Users(); loader.onLoad(() => { void loader.load(id); }); return (await loader.load(id)).id; }',
  },
  {
    title: 'an import under another name',
    creates:
      "import { Users as Loader } from 'OWNER';\nexport function show(id: string) { return new Loader().load(id); }",
  },
  {
    title: 'a class exported as the default',
    owner: CLASS.replace('export class', 'export default class'),
    creates:
      "import Users from 'OWNER';\nexport function show(id: string) { return new Users().load(id); }",
  },
  {
    title: 'a named local function that runs at once',
    creates:
      'export async function show() { const loader = new Users(); async function one(id: string) { return loader.load(id); } ids.forEach(one); return (await Promise.all(ids.map(one))).length; }',
  },
  {
    title: 'a condition',
    creates:
      "export async function show(id: string) { const loader = new Users(); return loader ? (await loader.load(id)).id : ''; }",
  },
  {
    title: 'a pattern that takes it apart',
    creates:
      "export async function show(id: string) { const [first, , ...rest] = [new Users(), 1, 2]; return rest.length ? (await first.load(id)).id : ''; }",
  },
  {
    title: 'a function called in place',
    creates:
      'export const show = async (id: string) => { const loader = new Users(); const user = await (async () => loader.load(id))(); return user.id; };',
  },
  {
    title: 'a local nobody uses',
    creates: 'export function show(id: string) { const loader = new Users(); return id; }',
  },
  {
    title: 'a list made by a chain of calls',
    creates:
      'export async function show(id: string) { const all = new Set<Users>().add(new Users()); all.add(new Users()); for (const each of all) { await each.load(id); } }',
  },
  {
    title: 'a place in a list',
    creates:
      'export function show() { const loader = new Users(); return ids[loader.load.length]; }',
  },
  {
    title: 'an unmarked field of a class made per call',
    creates:
      'class Page { loader = new Users(); show(id: string) { return this.loader.load(id); } }\nexport function show(id: string) { return new Page().show(id); }',
  },
  {
    title: 'a method of any value with the same name',
    creates:
      "import other from './other/index';\nexport function show(id: string) { (other as any).Users(); return new Users().load(id); }",
  },
];

const LASTING: readonly Case[] = [
  {
    title: 'a module variable',
    creates:
      'const loader = new Users();\nexport function show(id: string) { return loader.load(id); }',
  },
  {
    title: 'a module variable set on first use',
    creates:
      'let loader: Users | undefined;\nexport function show(id: string) { loader ??= new Users(); return loader.load(id); }',
  },
  {
    title: 'a static field',
    creates: 'export class Page { static readonly loader = new Users(); }',
  },
  {
    title: 'a field of a shared object',
    creates: 'export function start() { shared.loader = new Users(); }',
  },
  {
    title: 'a field of a class that lives on',
    creates:
      'class Page { private readonly loader = new Users(); show(id: string) { return this.loader.load(id); } }\nexport const page = new Page();',
  },
  {
    title: 'a field of a class nobody creates in view',
    creates:
      'export class Page { private readonly loader = new Users(); show(id: string) { return this.loader.load(id); } }',
  },
  {
    title: 'a returned closure',
    creates:
      'export function createShow() { const loader = new Users(); return (id: string) => loader.load(id); }',
  },
  {
    title: 'a returned object of functions',
    creates:
      'export function createPage() { const loader = new Users(); return { show(id: string) { return loader.load(id); } }; }',
  },
  {
    title: 'a returned wrapper',
    creates:
      'export function createPage() { const loader = new Users(); const page = wrap(loader); return { page }; }',
  },
  {
    title: 'a listener',
    creates:
      "export function start() { const loader = new Users(); events.on('show', () => { void loader.load('1'); }); }",
  },
  {
    title: 'a registration',
    creates: 'export function start() { const loader = new Users(); register(loader); }',
  },
  {
    title: 'an endless loop',
    creates:
      "export async function work() { const loader = new Users(); while (true) { await loader.load('1'); } }",
  },
  {
    title: 'a default of a parameter that a returned function uses',
    creates:
      'export function createShow(loader = new Users()) { return (id: string) => loader.load(id); }',
  },
  {
    title: 'one lasting creation among short ones',
    creates:
      'const kept = new Users();\nexport function show(id: string) { return new Users().load(id) ?? kept.load(id); }',
  },
  {
    title: 'the class itself handed on',
    creates: 'register(Users);\nexport function show(id: string) { return new Users().load(id); }',
  },
  {
    title: 'a subclass',
    creates:
      'class More extends Users {}\nexport function show(id: string) { new More(); return new Users().load(id); }',
  },
  {
    title: 'a map whose results hold it',
    creates:
      'export function show() { const loader = new Users(); const pages = ids.map((id) => { const get = () => loader.load(id); const page = wrap(get); return page; }); return { pages }; }',
  },
  {
    title: 'a server that gets its handler',
    creates:
      "export function main() { const loader = new Users(); const server = createServer(() => loader.load('1')); server.close(); }",
  },
  {
    title: 'a worker that gets its handler',
    creates:
      "export function main() { const loader = new Users(); const worker = new Worker(() => loader.load('1')); worker.close(); }",
  },
  {
    title: 'a service that is started',
    creates:
      'export async function main() { const service = new Service(new Users()); await service.start(); }',
  },
  {
    title: 'a server that is made with it and listens',
    creates:
      'export async function main() { const server = await createServer({ loader: new Users() }); await server.listen(); }',
  },
  {
    title: 'a plugin that is registered and awaited',
    creates:
      'export async function main() { const loader = new Users(); await app.register({ loader }); }',
  },
  {
    title: 'a list that came in',
    creates: 'export function fill(all: Users[]) { all.push(new Users()); }',
  },
  {
    title: 'an object that came in',
    creates: 'export function fill(page: { loader?: Users }) { page.loader = new Users(); }',
  },
  {
    title: 'a local function that hands it out',
    creates:
      'export function createPage() { const loader = new Users(); const get = () => loader; const held = get(); return { held }; }',
  },
  { title: 'a generator', creates: 'export function* all() { yield new Users(); }' },
  { title: 'an exported default value', creates: 'export default new Users();' },
  {
    title: 'an export under another name',
    creates:
      "export { Users as Loader } from 'OWNER';\nimport { Users } from 'OWNER';\nexport function show(id: string) { return new Users().load(id); }",
  },
  {
    title: 'a local socket that gets a listener',
    creates:
      "export function main() { const loader = new Users(); const socket = new Socket(); socket.addEventListener('x', () => { void loader.load('1'); }); socket.onmessage = () => { void loader.load('2'); }; }",
  },
  {
    title: 'a local socket whose handler is set',
    creates:
      "export function main() { const loader = new Users(); const socket = new Socket(); socket.onmessage = () => { void loader.load('2'); }; }",
  },
  {
    title: 'a bound method that is returned',
    creates:
      'export function createPage() { const loader = new Users(); return { load: loader.load.bind(loader) }; }',
  },
  {
    title: 'a named local function given to a worker',
    creates:
      "export function main() { const loader = new Users(); const work = () => loader.load('1'); const worker = new Worker(work); worker.close(); }",
  },
  {
    title: 'a loop that checks at its end',
    creates:
      "export async function work() { const loader = new Users(); do { await loader.load('1'); } while (true); }",
  },
  {
    title: 'a bot that logs in',
    creates:
      'export async function main() { const bot = new Service(new Users()); await bot.login(); }',
  },
  {
    title: 'a named function whose results hold it',
    creates:
      'export function show() { const loader = new Users(); function open(id: string) { return wrap(() => loader.load(id)); } const pages = ids.map(open); return { pages }; }',
  },
  {
    title: 'a method taken off and returned',
    creates: 'export function createPage() { const { load } = new Users(); return { load }; }',
  },
  {
    title: 'an endless for loop',
    creates:
      "export async function work() { const loader = new Users(); for (;;) { await loader.load('1'); } }",
  },
  {
    title: 'a stream that is read',
    creates:
      'export async function work(all: AsyncIterable<string>) { const loader = new Users(); for await (const id of all) { await loader.load(id); } }',
  },
  {
    title: 'a slot of a list that came in',
    creates: 'export function fill(all: Users[]) { all[0] = new Users(); }',
  },
  {
    title: 'a local class that uses it',
    creates:
      'export function createPage() { const loader = new Users(); return class { show(id: string) { return loader.load(id); } }; }',
  },
  { title: 'a wrapper at module level', creates: 'export const page = wrap(new Users());' },
  { title: 'a function at module level that a call gets', creates: 'wrap(() => new Users());' },
  {
    title: 'a local object whose method returns it',
    creates:
      'export async function show() { const loader = new Users(); const page = { get() { return loader; } }; await run(page); }',
  },
  { title: 'a file that returns it', creates: 'return new Users();' },
];

const IN_USE = 'export const show = (id: string) => new Users().load(id);';
const KEPT = 'export const kept = new Users();';

const SHORT_LIVED_FACTORIES: readonly Case[] = [
  {
    title: 'an arrow function called at each call',
    owner: ARROW_FACTORY,
    creates: 'export const show = (id: string) => createLoader()(id);',
  },
  { title: 'a class that only a test keeps', creates: IN_USE, inTest: KEPT },
  {
    title: 'a factory whose function stays local',
    owner: FACTORY,
    creates:
      'export async function show(id: string) { const load = createLoader(); return load(id); }',
  },
  {
    title: 'a factory made at each call',
    owner: FACTORY,
    creates: 'export const show = (id: string) => createLoader()(id);',
  },
];

const LASTING_FACTORIES: readonly Case[] = [
  {
    title: 'an arrow function called at module level',
    owner: ARROW_FACTORY,
    creates: 'export const load = createLoader();',
  },
  {
    title: 'a method nobody in the file calls',
    owner: METHOD,
    creates: 'export const show = (id: string) => new Users().reader()(id);',
  },
  {
    title: 'a class that only a test creates',
    creates: 'export type Loader = Users;',
    inTest: IN_USE,
  },
  {
    title: 'a factory called at module level',
    owner: FACTORY,
    creates: 'export const load = createLoader();',
  },
  {
    title: 'a factory that is only named in a type',
    owner: FACTORY,
    creates: 'export type Load = ReturnType<typeof createLoader>;',
  },
];

const silent = [...SHORT_LIVED, ...SHORT_LIVED_FACTORIES];
const reported = [...LASTING, ...LASTING_FACTORIES];

function creatingFile({ creates, owner = CLASS }: Case, index: number): string {
  const file = `./case-${String(index + 1)}`;
  const isImported = creates.includes('OWNER');
  const name = owner.includes('createLoader') ? 'createLoader' : 'Users';
  return `${isImported ? '' : `import { ${name} } from '${file}';\n`}${creates.replaceAll('OWNER', file)}`;
}

function creatingFiles(each: Case, index: number): [string, string][] {
  const name = `creating-${String(index + 1)}`;
  const files: [string, string][] = [[`${name}.ts`, creatingFile(each, index)]];
  return each.inTest === undefined
    ? files
    : [...files, [`${name}.test.ts`, creatingFile({ ...each, creates: each.inTest }, index)]];
}

const { tester, typed } = typedIoProject(
  'creating-files',
  DECLARED,
  Object.fromEntries([...silent, ...reported].flatMap(creatingFiles)),
);

tester.run('no-cached-rejection by the files that create the owner', rule, {
  valid: silent.map(({ title, owner = CLASS }) => ({
    ...typed(owner),
    name: `${title} is short-lived`,
  })),
  invalid: reported.map(({ title, owner = CLASS }) => ({
    ...typed(owner),
    name: `${title} is lasting`,
    errors: [{ messageId: 'keptPerKey' }],
  })),
});
