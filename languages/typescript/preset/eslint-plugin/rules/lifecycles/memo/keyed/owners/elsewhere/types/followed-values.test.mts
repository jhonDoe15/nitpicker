import {
  runCreatingFiles,
  type Case,
} from '../../../../../../../test-support/promises/creating-files-project.mts';
import {
  HIT,
  inFactory,
  PRELUDE,
  STORE,
} from '../../../../../../../test-support/promises/kept-promise-cases.mts';

const METHOD = `${PRELUDE}export class Users { reader() { const users = new Map<string, Promise<User>>(); return (id: string) => { ${HIT} ${STORE} }; } }`;

const SHORT_LIVED: readonly Case[] = [
  {
    title: 'a reader of a built-in type given to a call that is awaited',
    owner: inFactory(`return (id: string) => { ${HIT} ${STORE} };`).replace(
      'createLoader()',
      'createLoader(): Function',
    ),
    creates:
      'declare function settle(value: unknown): Promise<unknown>;\nexport async function open() { const rows = await settle(createLoader()); return rows; }\nexport const rows = open();',
  },
  {
    title: 'a key that finds another value',
    creates:
      'export function has(rows: Record<string, number>) { const loader = new Users(); return rows[String(loader)] ?? rows[loader as any]; }',
  },
  {
    title: 'a method that its base class does not name',
    creates:
      'class Base { size = 1; }\nclass Yard extends Base { moorAll() { return new Users(); } }\nexport const once = (id: string) => new Yard().moorAll().load(id);',
  },
  {
    title: 'a subclass made at each call',
    creates:
      'class Fresh extends Users {}\nexport const show = (id: string) => new Fresh().load(id);',
  },
  {
    title: 'a map in a method called at each call',
    creates: 'export const show = (id: string) => new Users().reader()(id);',
    owner: METHOD,
  },
  {
    title: 'a method that makes it at each call',
    creates:
      'class Pages { open() { return new Users(); } }\nexport const show = (id: string) => new Pages().open().load(id);',
  },
  {
    title: 'a function field that makes it at each call',
    creates:
      'class Shelf { readonly take = () => new Users(); }\nexport const show = (id: string) => new Shelf().take().load(id);',
  },
  {
    title: 'a method called through its abstract class',
    creates:
      'abstract class Source { protected abstract fresh(): Users; show(id: string) { return this.fresh().load(id); } }\nexport class Files extends Source { protected fresh() { return new Users(); } }',
  },
  {
    title: 'an object method called through its type',
    creates:
      'type Adapter = { bind(): Users };\nconst adapter: Adapter = { bind() { return new Users(); } };\nconst use = (each: Adapter, id: string) => each.bind().load(id);\nexport const show = (id: string) => use(adapter, id);',
  },
  {
    title: 'a method called through the type its class implements',
    creates:
      'interface Desk { seat: () => Users }\nexport class Office implements Desk { seat = () => new Users(); }\nexport const show = (desk: Desk, id: string) => desk.seat().load(id);',
  },
  {
    title: 'text made from it that is kept',
    creates:
      "let last = '';\nexport async function show(id: string) { const loader = new Users(); last = String((await loader.load(id)).id); last = `${rowOf(loader).id}`; }",
  },
  {
    title: 'rows made from it that are kept',
    creates:
      'const rows: Row[] = [];\nexport async function show(id: string) { const loader = new Users(); await loader.load(id); rows.push(rowOf(loader)); }',
  },
  {
    title: 'a callback whose result is awaited',
    creates:
      'export async function show() { const rows = await run(() => wrap(new Users())); return rows.length; }',
  },
  {
    title: 'a wrapper that runs a callback',
    creates:
      'export async function show(id: string) { const found = limit(() => new Users()); return (await found.load(id)).id; }',
  },
  {
    title: 'a function of the project that runs a callback',
    creates:
      'function each(visit: (id: string) => void) { ids.forEach(visit); }\nexport async function show(id: string) { const loader = new Users(); await loader.load(id); each((found) => loader.load(found)); }',
  },
  {
    title: 'a function of the project that takes options',
    creates:
      'function visit({ all, seen }: { all: string[]; seen: (id: string) => unknown }) { for (const id of all) { seen(id); } }\nexport function show() { const loader = new Users(); visit({ all: ids, seen: (id) => loader.load(id) }); }',
  },
  {
    title: 'a function of the project that wraps a callback',
    creates:
      'function named(load: (id: string) => Promise<unknown>) { return { load }; }\nexport async function show(id: string) { const loader = new Users(); const tool = named((each) => loader.load(each)); await tool.load(id); }',
  },
  {
    title: 'an option beside one that is kept',
    creates:
      'function visit({ all, seen, ...others }: { all: string[]; seen: (id: string) => unknown; name?: string }) { shared.loader = [all, others]; for (const id of all) { seen(id); } }\nexport function show() { const loader = new Users(); const seen = (id: string) => loader.load(id); visit({ all: ids, seen }); }',
  },
  {
    title: 'a method beside another type with that name',
    creates:
      "type Host = { dock(): Users };\nconst host1: Host = { dock() { return new Users(); } };\nconst use = (each: Host, id: string) => each.dock().load(id);\nexport const show = (id: string) => use(host1, id);\nexport const other = (each: { dock(name: string): string }) => { shared.loader = each.dock('1'); };",
  },
];

const LASTING: readonly Case[] = [
  {
    title: 'a subclass that is kept',
    creates:
      'class Fresh extends Users {}\nexport const kept = new Fresh();\nexport const show = (id: string) => new Users().load(id);',
  },
  {
    title: 'a subclass that goes to a container',
    creates: 'class Fresh extends Users {}\nregister(Fresh);',
  },
  {
    title: 'a type that is all that extends it',
    creates: 'export interface Loader extends Users { name: string }',
  },
  {
    title: 'a kept list whose new length is asked',
    creates: 'const all: Users[] = [];\nexport const isFull = () => all.push(new Users()) > 3;',
  },
  {
    title: 'a kept map that fills in',
    creates:
      'const all = new Map<string, Users>();\nexport const show = (id: string) => getOrCreate(all, id, new Users()).load(id);',
  },
  {
    title: 'an awaited call of an object that keeps it',
    creates: 'export async function begin() { await host.attach(new Users()); }',
  },
  {
    title: 'an object made only for its constructor',
    creates: 'export function begin() { new Service(new Users()); }',
  },
  {
    title: 'an object that others share',
    creates:
      'export function begin() { const all = Object.assign(shared, { loader: new Users() }); return Object.keys(all).length; }',
  },
  {
    title: 'a method whose result is kept',
    creates:
      'class Halls { enter() { return new Users(); } }\nexport const kept = new Halls().enter();',
  },
  {
    title: 'a method that is handed on',
    creates: 'class Doors { unlock() { return new Users(); } }\nregister(new Doors().unlock);',
  },
  {
    title: 'a method that nobody calls',
    creates: 'export class Rooms { lend() { return new Users(); } }',
  },
  {
    title: 'a method whose result is kept through its type',
    creates:
      'type Lender = { borrow(): Users };\nconst lender: Lender = { borrow() { return new Users(); } };\nconst keep = (each: Lender) => { shared.loader = each.borrow(); };\nkeep(lender);',
  },
  {
    title: 'a method that may be called on anything',
    creates:
      'class Vault { reveal() { return new Users(); } }\nexport const once = (id: string) => new Vault().reveal().load(id);\nexport function begin(vault: any) { shared.loader = vault.reveal(); }',
  },
  {
    title: 'a value of any type made from it',
    creates: 'export function begin() { shared.loader = anythingOf(new Users()); }',
  },
  {
    title: 'an awaited result that gives it back',
    creates:
      'export async function open() { const page = await pageOf(new Users()); return page; }\nexport const page = open();',
  },
  {
    title: 'a returned promise that gives it back',
    creates:
      'export async function open() { return pageOf(new Users()); }\nexport const page = open();',
  },
  {
    title: 'a function of the project that keeps a callback',
    creates:
      "const undo: unknown[] = [];\nfunction later(run: () => unknown) { undo.push(run); }\nexport function begin() { const loader = new Users(); later(() => loader.load('1')); }",
  },
  {
    title: 'a function of the project that takes any number',
    creates:
      "function together(...runs: (() => unknown)[]) { shared.loader = runs; }\nexport function begin() { const loader = new Users(); together(() => loader.load('1')); }",
  },
  {
    title: 'an option that is kept',
    creates:
      'function visit({ seen: kept }: { seen: (id: string) => unknown }) { shared.loader = kept; }\nexport function begin() { const loader = new Users(); visit({ seen: (id) => loader.load(id) }); }',
  },
  {
    title: 'an option among the others',
    creates:
      'function visit({ all, ...others }: { all: string[]; seen: (id: string) => unknown }) { shared.loader = others; return all; }\nexport function begin() { const loader = new Users(); visit({ all: ids, seen: (id) => loader.load(id) }); }',
  },
  {
    title: 'an option of a whole object',
    creates:
      'function visit(options: { seen: (id: string) => unknown }) { shared.loader = options; }\nexport function begin() { const loader = new Users(); visit({ seen: (id) => loader.load(id) }); }',
  },
  {
    title: 'a method that fits another type',
    creates:
      'type Pier = { moor(): Users };\nconst pier: Pier = { moor() { return new Users(); } };\nexport const once = (id: string) => pier.moor().load(id);\nexport const keep = (each: { moor(): unknown }) => { shared.loader = each.moor(); };\nkeep(pier);',
  },
];

runCreatingFiles('followed-values', SHORT_LIVED, LASTING);
