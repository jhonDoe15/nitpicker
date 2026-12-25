import { typescriptRuleTester } from '../../../../../test-support/rule-tester.mts';
import { rule } from '../../no-costly-collection-form.mts';
import { reported, silent } from '../../forms/test-support/marked-cases.mts';

const FOLLOWED = 20;

function rebuilt(list: string) {
  return { messageId: 'rebuiltTable', data: { table: 'new Set', list } };
}

function handedAlong(steps: number, table: string): string {
  const hops = Array.from({ length: steps }, (_, index) => {
    const next = `f${String(index + 1)}(list, id)`;
    return `function f${String(index)}(list: User[], id: string) { ${next}; ${next}; }`;
  });
  return [
    ...hops,
    `function f${String(steps)}(list: User[], id: string) { return ${table}(list).has(id); }`,
    'export function all(users: User[], ids: string[]) { for (const id of ids) { f0(users, id); } }',
  ].join('\n');
}

typescriptRuleTester().run('no-costly-collection-form: lists that change between the items', rule, {
  valid: [
    silent(
      'an imported list grows in the loop',
      "import { store, users } from './store';\nexport function all(ids: string[]) { for (const id of ids) { if (!new Set(users).has(id)) { users.push(id); } } }",
    ),
    silent(
      'a list of an imported object grows in the loop',
      "import { store, users } from './store';\nexport function all(ids: string[]) { for (const id of ids) { if (!new Set(store.items).has(id)) { store.items.push(id); } } }",
    ),
    silent(
      'a static list of a class grows in the loop',
      'class Registry { static items: string[] = []; }\nexport function all(ids: string[]) { for (const id of ids) { if (!new Set(Registry.items).has(id)) { Registry.items.push(id); } } }',
    ),
    silent(
      'a member of a global object is state anyone may change',
      'export function all(ids: string[]) { for (const id of ids) { if (!new Set(window.items).has(id)) { use(id); } } }',
    ),
    silent(
      'a method of the owner may load the list anew',
      'export function all(repo: Repo, ids: string[]) { for (const id of ids) { if (!new Set(repo.items).has(id)) { repo.load(id); } } }',
    ),
    silent(
      'the owner is handed to a function of another file',
      "import { refresh } from './refresh';\nexport async function all(state: State, ids: string[]) { for (const id of ids) { if (!new Set(state.users).has(id)) { await refresh(state, id); } } }",
    ),
    silent(
      'an object of keys is written by a built-in function',
      'export function all(seen: Seen, ids: string[]) { for (const id of ids) { if (!new Set(Object.keys(seen)).has(id)) { Object.assign(seen, { [id]: 1 }); } } }',
    ),
    silent(
      'a loop waits for the list to change',
      'export async function wait(state: State, id: string) { while (true) { await sleep(1); if (new Set(state.done).has(id)) { return; } } }',
    ),
    silent(
      'a loop waits for a list that a function gets',
      'function known(done: string[], id: string) { return new Set(done).has(id); }\nexport async function wait(state: State, id: string) { do { await sleep(1); } while (!known(state.done, id)); }',
    ),
    silent(
      'a named filter reads state that changes',
      'export function all(users: User[], ids: string[]) { const done = new Set<string>(); const isOpen = (user: User) => !done.has(user.id); for (const id of ids) { if (!new Set(users.filter(isOpen)).has(id)) { done.add(id); } } }',
    ),
    silent(
      'a named filter reads the item',
      'export function all(users: User[], ids: string[]) { for (const id of ids) { function isOther(user: User) { return user.id > id; } if (new Set(users.filter(isOther)).has(id)) { use(id); } } }',
    ),
    silent(
      'a function in the table counts its calls',
      'let count = 0;\nconst next = () => count++;\nexport function all(users: User[], ids: string[]) { for (const id of ids) { if (!new Set(users.map((user) => user.level + next())).has(id)) { use(id); } } }',
    ),
    silent(
      'a random number in the table',
      'export function all(users: User[], ids: string[]) { for (const id of ids) { if (!new Set(users.map((user) => user.level * Math.random())).has(id)) { use(id); } } }',
    ),
    silent(
      'the arguments of a function',
      'function known(id: string) { return new Set(arguments).has(id); }\nexport function all(ids: string[]) { for (const id of ids) { known(id); } }',
    ),
    silent(
      'a loop waits and asks a function for the list',
      'function known(done: string[], id: string) { return new Set(done).has(id); }\nexport async function wait(state: State, id: string) { while (true) { await sleep(1); if (known(state.done, id)) { return; } } }',
    ),
    silent(
      'a call leaves the list out',
      'function known(id: string, users?: User[]) { return new Set(users).has(id); }\nexport function all(ids: string[]) { for (const id of ids) { known(id); } }',
    ),
    silent(
      'the list is an item of a walk inside the loop',
      'export function all(rows: Row[][], ids: string[]) { for (const id of ids) { rows.forEach((row) => { use(new Set(row).has(id)); }); } }',
    ),
    silent(
      'a variable of the loop holds the list',
      'export function all(ids: string[]) { for (const id of ids) { let users = read(id); use(new Set(users).has(id)); } }',
    ),
    silent(
      'a constant of the loop is read for the item',
      'export function all(ids: string[]) { for (const id of ids) { const users = read(id); use(new Set(users).has(id)); } }',
    ),
    silent(
      'a class of the loop holds the list',
      'export function all(ids: string[]) { for (const id of ids) { class Local { static items = read(id); } use(new Set(Local.items).has(id)); } }',
    ),
    silent(
      'a function makes the list',
      'export function all(users: User[], ids: string[]) { for (const id of ids) { if (!new Set(read(users)).has(id)) { use(id); } } }',
    ),
    silent(
      'one of two lists is chosen',
      'export function all(users: User[], ids: string[]) { for (const id of ids) { if (!new Set(users.length > 0 ? users : ids).has(id)) { use(id); } } }',
    ),
    silent(
      'a table that may be set again',
      'export function all(users: User[], ids: string[]) { for (const id of ids) { let known = new Set(users); use(known.has(id)); } }',
    ),
    silent('more functions in between than are followed', handedAlong(FOLLOWED, 'new Set')),
  ],
  invalid: [
    reported(
      'an imported list that stays the same',
      "import { store, users } from './store';\nexport function all(ids: string[]) { for (const id of ids) { if (!«new Set(users).has(id)) { use(id); } } }",
      rebuilt('users'),
    ),
    reported(
      'a list of an imported object that stays the same',
      "import { store, users } from './store';\nexport function all(ids: string[]) { for (const id of ids) { if (!«new Set(store.items).has(id)) { use(id); } } }",
      rebuilt('store.items'),
    ),
    reported(
      'a list that is only read in the loop',
      'export function all(users: User[], ids: string[]) { for (const id of ids) { if (!«new Set(users).has(id)) { console.log(users.length, users.find((user) => user.id === id), users.slice(1)); } } }',
      rebuilt('users'),
    ),
    reported(
      'a list written to a copy',
      'export function all(seen: Seen, ids: string[]) { for (const id of ids) { if (!«new Set(Object.keys(seen)).has(id)) { Object.assign({}, seen); } } }',
      rebuilt('seen'),
    ),
    reported(
      'a loop that waits for something else',
      'export async function wait(users: User[]) { while (true) { const id = await next(); if («new Set(users).has(id)) { return; } } }',
      rebuilt('users'),
    ),
    reported(
      'a named filter that only reads the item',
      'export function all(users: User[], ids: string[]) { const isOpen = (user: User) => user.open; for (const id of ids) { if (!«new Set(users.filter(isOpen)).has(id)) { use(id); } } }',
      rebuilt('users'),
    ),
    reported(
      'a function declared in the file that maps the list',
      'function idOf(user: User) { return user.id; }\nexport function all(users: User[], ids: string[]) { for (const id of ids) { if (!«new Set(users.map(idOf)).has(id)) { use(id); } } }',
      rebuilt('users'),
    ),
    reported(
      'a method of an imported object maps the list',
      "import path from 'node:path';\nexport function all(files: string[], ids: string[]) { for (const id of ids) { if (!«new Set(files.map((file) => path.resolve(file))).has(id)) { use(id); } } }",
      rebuilt('files'),
    ),
    reported(
      'a constant that is made from itself',
      'export function all(ids: string[]) { for (const id of ids) { const node = node.child; «new Set(node).has(id); } }',
      rebuilt('node'),
    ),
    reported(
      'the map of an effect inside a walk over a list',
      'export const all = (users: User[], ids: string[], saved: Effect<Row>) => ids.map((id) => Effect.map(saved, () => «new Set(users).has(id)));',
      rebuilt('users'),
    ),
    reported(
      'a walk over a list inside the map of an effect',
      'export const all = (users: User[], ids: string[], saved: Effect<Row>) => Effect.map(saved, () => ids.map((id) => «new Set(users).has(id)));',
      rebuilt('users'),
    ),
    reported(
      'a loop of the file itself',
      "import { ids, users } from './users';\nfor (const id of ids) { if («new Set(users).has(id)) { use(id); } }",
      rebuilt('users'),
    ),
    reported(
      'a list around two functions that call each other',
      'export function all(users: User[], ids: string[]) { function isKnown(id: string) { return «new Set(users).has(id); } function check(id: string) { return isKnown(id); } for (const id of ids) { check(id); } }',
      rebuilt('users'),
    ),
    reported(
      'a computed member of a global object',
      'export function all(users: User[], kind: Kind, ids: string[]) { for (const id of ids) { if (!«new Set(users.map((user) => Math[kind](user.level))).has(id)) { use(id); } } }',
      rebuilt('users'),
    ),
    reported(
      'an effect for each item',
      'export const all = (users: User[], ids: string[]) => Effect.forEach(ids, (id) => save(«new Set(users).has(id)));',
      rebuilt('users'),
    ),
    reported(
      'as many functions in between as are followed',
      handedAlong(FOLLOWED - 1, '«new Set'),
      rebuilt('list'),
    ),
  ],
});
