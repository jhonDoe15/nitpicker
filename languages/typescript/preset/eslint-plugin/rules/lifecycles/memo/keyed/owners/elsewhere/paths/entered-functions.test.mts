import {
  runCreatingFiles,
  type Case,
} from '../../../../../../../test-support/promises/creating-files-project.mts';

const SHORT_LIVED: readonly Case[] = [
  {
    title: 'a list that tells its length',
    creates:
      "export async function main() { const all: Users[] = []; const size = all.push(new Users()); await all[0]?.load('1'); return size; }",
  },
  {
    title: 'a dropped function that only reads',
    creates:
      "async function warm(loader: Users) { await loader.load('1'); }\nexport function main() { warm(new Users()); }",
  },
  {
    title: 'a function named like one that keeps, which only reads',
    creates:
      "async function mountRows(loader: Users) { await loader.load('1'); }\nexport async function main() { const loader = new Users(); await mountRows(loader); }",
  },
  {
    title: 'a function with a step nobody can tell',
    creates:
      "async function draw(loader: Users) { anythingOf(loader); await loader.load('1'); }\nexport async function main() { const loader = new Users(); await draw(loader); }",
  },
  {
    title: 'a loop that ends at the last page',
    creates:
      "export async function main() { const loader = new Users(); for (;;) { const page = await loader.load('1'); if (page === undefined) { break; } } }",
  },
  {
    title: 'a loop that returns at the last page',
    creates:
      "export async function main() { const loader = new Users(); while (true) { const page = await loader.load('1'); if (page === undefined) { return; } } }",
  },
  {
    title: 'a loop with a labelled end',
    creates:
      'export async function main() { const loader = new Users(); pages: for (;;) { for (const id of ids) { if ((await loader.load(id)).id === id) { break pages; } } } }',
  },
  {
    title: 'a variable that a returned helper fills',
    creates:
      'type Reads = { setting(): Users };\nfunction readsOf(): Reads { let loader: Users | undefined; return { setting: () => { loader ??= new Users(); return loader; } }; }\nexport const show = (id: string) => readsOf().setting().load(id);',
  },
  {
    title: 'an optional method of a type',
    creates:
      'type Office = { seat?: () => Users };\nconst office: Office = { seat: () => new Users() };\nconst use = (each: Office, id: string) => each.seat?.().load(id);\nexport const show = (id: string) => use(office, id);',
  },
  {
    title: 'a method called with another host',
    creates:
      'class Facet { static loader(this: unknown) { return new Users(); } }\nexport const show = (id: string) => Facet.loader.call(ids).load(id);',
  },
  {
    title: 'a callback whose result a function hands back',
    creates:
      'function timed<T>(work: () => T): T { const made = work(); return made; }\nexport async function main(id: string) { const loader = timed(() => new Users()); return (await loader.load(id)).id; }',
  },
  {
    title: 'a function that calls itself with it',
    creates:
      "async function walk(loader: Users, left: string[]) { await loader.load(left[0] ?? ''); if (left.length > 1) { await walk(loader, left.slice(1)); } }\nexport async function main() { const loader = new Users(); await walk(loader, ids); }",
  },
];

const LASTING: readonly Case[] = [
  {
    title: 'a dropped function that stores it',
    creates:
      'function note(loader: Users) { shared.loader = loader; }\nexport function main() { note(new Users()); }',
  },
  {
    title: 'a helper that an endless loop asks for it',
    creates:
      "export async function main() { const loader = new Users(); const get = () => loader; while (true) { await get().load('1'); } }",
  },
  {
    title: 'a function that keeps it on its host',
    creates: 'export function Page(this: { loader?: Users }) { this.loader = new Users(); }',
  },
  {
    title: 'a loop in which only a callback returns',
    creates:
      'export async function main() { const loader = new Users(); while (true) { await Promise.all(ids.map((id) => { return loader.load(id); })); } }',
  },
  {
    title: 'an awaited function that gives it to a server',
    creates:
      "declare const web: { get(path: string, run: () => unknown): void };\nasync function wire(loader: Users) { web.get('/', () => loader.load('1')); }\nexport async function main() { const loader = new Users(); await wire(loader); }",
  },
  {
    title: 'a function whose answer is used and that stores it',
    creates:
      "let kept: Users | undefined;\nfunction configure(loader: Users) { kept = loader; return true; }\nexport const main = () => (configure(new Users()) ? kept?.load('1') : undefined);",
  },
  {
    title: 'a dropped function that never ends',
    creates:
      "async function poll(loader: Users) { while (true) { await loader.load('1'); } }\nexport function main() { poll(new Users()); }",
  },
  {
    title: 'an awaited function that never ends',
    creates:
      "async function poll(loader: Users) { for (;;) { for (const id of ids) { if (id === '') { break; } await loader.load(id); } } }\nexport async function main() { await poll(new Users()); }",
  },
  {
    title: 'a function named like one that keeps, which does',
    creates:
      'async function mountRows(loader: Users) { shared.loader = loader; }\nexport async function main() { const loader = new Users(); await mountRows(loader); }',
  },
  {
    title: 'a callback whose result a container shares',
    creates:
      'declare const box: { singleton<T>(make: () => T): T };\nexport async function main(id: string) { const loader = box.singleton(() => new Users()); return (await loader.load(id)).id; }',
  },
  {
    title: 'a callback whose result a function of the project stores',
    creates:
      'const all = new Map<string, unknown>();\nfunction once<T>(id: string, make: () => T): T { const made = make(); all.set(id, made); return made; }\nexport async function main(id: string) { const loader = once(id, () => new Users()); return (await loader.load(id)).id; }',
  },
  {
    title: 'a callback that a function never stops calling',
    creates:
      'function forever<T>(make: () => T): T { while (true) { make(); } }\nexport async function main(id: string) { const loader = forever(() => new Users()); return (await loader.load(id)).id; }',
  },
  {
    title: 'an answer whose type says nothing',
    creates:
      'interface Handle {}\nfunction serveIt(loader: Users): Handle { return { loader }; }\nlet kept: Handle | undefined;\nexport function main() { const handle = serveIt(new Users()); kept = handle; return kept; }',
  },
  {
    title: 'a step that two functions reach, one of them strictly',
    creates:
      'function put(loader: Users) { anythingOf(loader); }\nexport function main() { const loader = new Users(); const isPut = String(put(loader)); put(loader); return isPut; }',
  },
  {
    title: 'an owner also created from its built copy',
    creates:
      "import { Users } from 'OWNER';\nimport { Users as Built } from './dist/OWNER';\nexport const show = (id: string) => new Users().load(id);\nexport const kept = new Built();",
    built: 'export declare class Users { load(id: string): Promise<unknown>; }',
  },
];

runCreatingFiles('entered-functions', SHORT_LIVED, LASTING);
