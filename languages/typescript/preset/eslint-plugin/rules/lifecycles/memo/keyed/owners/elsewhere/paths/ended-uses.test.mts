import {
  runCreatingFiles,
  type Case,
} from '../../../../../../../test-support/promises/creating-files-project.mts';

const SHORT_LIVED: readonly Case[] = [
  {
    title: 'a function bound to it',
    creates:
      'async function admit(loader: Users, id: string) { return (await loader.load(id)).id; }\nexport async function main() { const go = admit.bind(null, new Users()); return Promise.all(ids.map((id) => go(id))); }',
  },
  {
    title: 'a follow-up kept in a variable',
    creates:
      "export async function main() { const loader = new Users(); const size = run('1').then(async (all) => (await loader.load(String(all[0]))).id.length); return await size; }",
  },
  {
    title: 'a listener that is taken off at the end',
    creates:
      "declare const bus: { subscribe(run: () => void): () => void };\nexport async function main() { const loader = new Users(); const off = bus.subscribe(() => { void loader.load('1'); }); try { await loader.load('2'); } finally { off(); } }",
  },
  {
    title: 'a subscription that is closed at the end',
    creates:
      "declare const bus: { subscribe(run: () => void): { unsubscribe(): void } };\nexport async function main() { const loader = new Users(); const held = bus.subscribe(() => { void loader.load('1'); }); await loader.load('2'); held.unsubscribe(); }",
  },
  {
    title: 'a list of pages that ends',
    creates:
      'async function* pagesOf(size: number) { yield String(size); }\nexport async function main() { const loader = new Users(); for await (const id of pagesOf(1)) { await loader.load(id); } }',
  },
  {
    title: 'a project function that starts one measured step',
    creates:
      "async function startItem(loader: Users) { return (await loader.load('1')).id; }\nexport async function main() { return await startItem(new Users()); }",
  },
  {
    title: 'a local function named like a start',
    creates:
      "export async function main() { const loader = new Users(); const startOne = () => loader.load('1'); return (await startOne()).id; }",
  },
  {
    title: 'an entry of a local table',
    creates:
      "export async function main(id: string) { const all: Record<string, Users> = {}; all['a'] = new Users(); return (await all['a'].load(id)).id; }",
  },
  {
    title: 'a loop with a stop flag that also ends at the last page',
    creates:
      'export async function main(signal: AbortSignal) { const loader = new Users(); while (!signal.aborted) { const id = ids.shift(); if (id === undefined) { break; } await loader.load(id); } }',
  },
  {
    title: 'a loop with more than a stop flag',
    creates:
      'export async function main(signal: AbortSignal) { const loader = new Users(); while (!signal.aborted && ids.length > 0) { await loader.load(String(ids.shift())); } }',
  },
];

const LASTING: readonly Case[] = [
  {
    title: 'a start that nobody can read',
    creates:
      'declare function serve(value: unknown): number;\nexport const main = () => serve(new Users());',
  },
  {
    title: 'a list that takes it apart',
    creates: 'export function main() { [shared.loader] = [new Users()]; }',
  },
  {
    title: 'a poll that only a stop signal ends',
    creates:
      "async function poll(loader: Users, signal: AbortSignal) { while (true) { if (signal.aborted) { return; } await loader.load('1'); } }\nexport function main(signal: AbortSignal) { void poll(new Users(), signal); }",
  },
  {
    title: 'a loop on a stop flag',
    creates:
      "let isStopped = false;\nexport const stop = () => { isStopped = true; };\nexport async function main() { const loader = new Users(); while (!isStopped) { await loader.load('1'); } }",
  },
  {
    title: 'a list of events',
    creates:
      'declare function eventsOf(name: string): AsyncIterable<string>;\nexport async function main() { const loader = new Users(); for await (const id of eventsOf("load")) { await loader.load(id); } }',
  },
  {
    title: 'a list of what a listener gets',
    creates:
      'declare function on(name: string): AsyncIterable<string>;\nexport async function main() { const loader = new Users(); for await (const id of on("load")) { await loader.load(id); } }',
  },
  {
    title: 'a list that a method gives',
    creates:
      'declare const queue: { all(): AsyncIterable<string> };\nexport async function main() { const loader = new Users(); for await (const id of queue.all()) { await loader.load(id); } }',
  },
  {
    title: 'a listener that only another function takes off',
    creates:
      "declare const bus: { subscribe(run: () => void): () => void };\nexport function main() { const loader = new Users(); const off = bus.subscribe(() => { void loader.load('1'); }); return () => { off(); }; }",
  },
  {
    title: 'a listener whose handle is only read',
    creates:
      "declare const bus: { subscribe(run: () => void): { id: string } };\nexport function main() { const loader = new Users(); const held = bus.subscribe(() => { void loader.load('1'); }); return held.id; }",
  },
  {
    title: 'a listener whose handle is taken apart',
    creates:
      "declare const bus: { subscribe(run: () => void): { id: string } };\nexport function main() { const loader = new Users(); const { id } = bus.subscribe(() => { void loader.load('1'); }); return id; }",
  },
  {
    title: 'an object bound to a container',
    creates:
      'declare const container: { bind(value: unknown): string };\nexport function main() { return container.bind(new Users()); }',
  },
  {
    title: 'a dropped follow-up',
    creates:
      "export function main() { const loader = new Users(); run('1').then(() => loader.load('1')); }",
  },
  {
    title: 'a project function that starts a server',
    creates:
      "function startServer(loader: Users) { return createServer(() => loader.load('1')).listen(); }\nexport async function main() { await startServer(new Users()); }",
  },
  {
    title: 'a table of the module',
    creates:
      "const all: Record<string, Users> = {};\nasync function wire(loader: Users) { all['a'] = loader; }\nexport async function main() { await wire(new Users()); }",
  },
  {
    title: 'the global object',
    creates:
      'async function wire(loader: Users) { (globalThis as any).loader = loader; }\nexport async function main() { await wire(new Users()); }',
  },
  {
    title: 'a method that is bound for later',
    creates:
      'class Shop { users() { return new Users(); } }\nexport const once = (id: string) => new Shop().users().load(id);\nconst make = Shop.prototype.users.bind(new Shop());\nexport const kept = make();',
  },
  {
    title: 'an awaited method that installs it',
    creates:
      'declare const site: { install(value: unknown): Promise<void> };\nasync function mountPage(loader: Users) { await site.install(loader); }\nexport async function main() { await mountPage(new Users()); }',
  },
];

runCreatingFiles('ended-uses', SHORT_LIVED, LASTING);
