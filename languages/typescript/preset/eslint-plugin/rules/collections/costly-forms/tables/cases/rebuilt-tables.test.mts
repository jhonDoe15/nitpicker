import { typescriptRuleTester } from '../../../../../test-support/rule-tester.mts';
import { rule } from '../../no-costly-collection-form.mts';
import { reported, silent } from '../../forms/test-support/marked-cases.mts';

function rebuilt(table: string, list: string) {
  return { messageId: 'rebuiltTable', data: { table, list } };
}

const OWNER = 'function nameOf(users: User[], id: string) {';

function called(body: string, callers: string): string {
  return `${OWNER}\n${body}\n}\n${callers}`;
}

const SEARCHED =
  'const byId = «new Map(users.map((user) => [user.id, user]));\n  return byId.get(id);';
const PLAIN = SEARCHED.replace('«', '');
const EACH =
  'export const all = (users: User[], ids: string[]) => ids.map((id) => nameOf(users, id));';

function handedAlong(steps: number): string {
  const hops = Array.from({ length: steps }, (_, index) => {
    const next = `f${String(index + 1)}(list)`;
    return `function f${String(index)}(list: number[]) { ${next}; ${next}; }`;
  });
  return [
    'function last(list: number[]) { return new Set(list).has(1); }',
    ...hops,
    `function f${String(steps)}(list: number[]) { return last(list) || last(list); }`,
    'f0(read());',
  ].join('\n');
}

typescriptRuleTester().run('no-costly-collection-form: tables built again per item', rule, {
  valid: [
    silent(
      'called once',
      called(PLAIN, 'export const one = (users: User[]) => nameOf(users, "a");'),
    ),
    silent(
      'another list per item',
      called(
        PLAIN,
        'export const all = (rows: Row[]) => rows.map((row) => nameOf(row.users, "a"));',
      ),
    ),
    silent(
      'the list grows in the loop',
      called(
        PLAIN,
        'export function all(ids: string[]) { const users: User[] = []; for (const id of ids) { nameOf(users, id); users.push({ id }); } }',
      ),
    ),
    silent(
      'the list is put in another order in the loop',
      called(
        PLAIN,
        'export function all(users: User[], ids: string[]) { for (const id of ids) { nameOf(users, id); users.sort(byName); } }',
      ),
    ),
    silent(
      'the list grows in a function it is handed to',
      called(
        PLAIN,
        'function add(list: User[]) { list.push({ id: "x" }); }\nexport function all(users: User[], ids: string[]) { for (const id of ids) { nameOf(users, id); add(users); } }',
      ),
    ),
    silent(
      'the list is replaced in the loop',
      called(
        PLAIN,
        'export function all(ids: string[]) { let users = read(); for (const id of ids) { nameOf(users, id); users = read(); } }',
      ),
    ),
    silent(
      'a few turns',
      called(
        PLAIN,
        'export const all = (users: User[]) => ["a", "b"].map((id) => nameOf(users, id));',
      ),
    ),
    silent(
      'a short list',
      `const USERS = [{ id: 'a' }, { id: 'b' }];\nexport const all = (ids: string[]) => ids.map((id) => new Map(USERS.map((user) => [user.id, user])).get(id));`,
    ),
    silent(
      'the loop ends after the first call',
      called(
        PLAIN,
        'export function first(users: User[], ids: string[]) { for (const id of ids) { return nameOf(users, id); } }',
      ),
    ),
    silent(
      'a table that grows is state of its own',
      'export const all = (users: User[], ids: string[]) => ids.map((id) => { const seen = new Set(users); seen.add(id); return seen.has(id); });',
    ),
    silent(
      'a table that is handed on',
      'export const all = (users: User[], ids: string[]) => ids.map((id) => { const seen = new Set(users); return walk(id, seen); });',
    ),
    silent(
      'a table kept outside the loop',
      'export function all(users: User[], ids: string[]) { const known = new Set(users); return ids.filter((id) => known.has(id)); }',
    ),
    silent(
      'the item decides what goes into the table',
      'export const all = (users: User[], ids: string[]) => ids.map((id) => new Map(users.filter((user) => user.level > id).map((user) => [user.id, user])).get(id));',
    ),
    silent(
      'a table of its own that only has the name of the built-in one',
      'class Map { constructor(readonly list: unknown[]) {} get(id: string) { return id; } }\nexport const all = (users: User[], ids: string[]) => ids.map((id) => new Map(users).get(id));',
    ),
    silent(
      'a memo keeps the table',
      'export function List({ users, ids }: Props) { const known = useMemo(() => new Set(users), [users]); return ids.map((id) => known.has(id)); }',
    ),
    silent(
      'an empty table',
      'export const all = (ids: string[]) => ids.map((id) => new Map().get(id));',
    ),
    silent(
      'the list is read from the item by name',
      'export const all = (rows: Row[]) => rows.map(({ users, id }) => new Set(users).has(id));',
    ),
    silent(
      'a field that may change between the calls',
      'class Users { users: User[] = []; has(ids: string[]) { return ids.map((id) => new Set(this.users).has(id)); } }',
    ),
    silent(
      'the map of an effect runs its function once',
      'export const all = (users: Effect<User[]>, saved: Effect<Row>) => Effect.flatMap(users, (list) => Effect.map(saved, (row) => new Set(list).has(row.id)));',
    ),
    silent(
      'arguments that are spread',
      called(PLAIN, 'export const all = (given: Given[]) => given.map((each) => nameOf(...each));'),
    ),
    silent(
      'a function that calls itself',
      'export function walk(users: User[], id: string): boolean { return new Set(users).has(id) || walk(users, `${id}x`); }',
    ),
    silent(
      'more than one list in the table',
      'export const all = (a: User[], b: User[], ids: string[]) => ids.map((id) => new Set([...a, ...b]).has(id));',
    ),
  ],
  invalid: [
    reported(
      'a read or call by key',
      'export const all = (users: User[], ids: string[]) => ids.map((id) => «Object.fromEntries(users)[id]());',
      rebuilt('Object.fromEntries', 'users'),
    ),
    reported('in a function called per item', called(SEARCHED, EACH), rebuilt('new Map', 'users')),
    reported(
      'through another function',
      `${called(SEARCHED, 'function titled(users: User[], id: string) { return `x ${nameOf(users, id)}`; }')}\nexport function all(users: User[], ids: string[]) { for (const id of ids) { titled(users, id); } }`,
      rebuilt('new Map', 'users'),
    ),
    reported(
      'in the loop itself',
      'export function all(users: User[], ids: string[]) { for (const id of ids) { const known = «new Set(users); if (known.has(id)) { use(id); } } }',
      rebuilt('new Set', 'users'),
    ),
    reported(
      'searched where it is built',
      'export const all = (users: User[], ids: string[]) => ids.filter((id) => «new Set(users.map((user) => user.id)).has(id));',
      rebuilt('new Set', 'users'),
    ),
    reported(
      'a list of an object',
      'export const all = (scope: Scope, ids: string[]) => ids.filter((id) => «new Set(scope.users).has(id));',
      rebuilt('new Set', 'scope.users'),
    ),
    reported(
      'a list with a name of its own in the loop',
      'export const all = (scope: Scope, ids: string[]) => ids.filter((id) => { const users = scope.users; return «new Set(users).has(id); });',
      rebuilt('new Set', 'users'),
    ),
    reported(
      'groups and records',
      'export const all = (users: User[], ids: string[]) => ids.map((id) => [«Map.groupBy(users, (user) => user.id).get(id), «Object.groupBy(users, (user) => user.id)[id], «Object.fromEntries(users.map((user) => [user.id, user]))[id]]);',
      rebuilt('Map.groupBy', 'users'),
      rebuilt('Object.groupBy', 'users'),
      rebuilt('Object.fromEntries', 'users'),
    ),
    reported(
      'the keys of an object',
      'export const all = (rows: Rows, ids: string[]) => ids.filter((id) => «new Set(Object.keys(rows)).has(id));',
      rebuilt('new Set', 'rows'),
    ),
    reported(
      'a copy of the list',
      'export const all = (users: User[], ids: string[]) => ids.filter((id) => «new Set([...users]).has(id));',
      rebuilt('new Set', 'users'),
    ),
    reported(
      'a function handed to the walk',
      'export function all(users: User[], ids: string[]) { const isKnown = (id: string) => «new Set(users).has(id); return ids.filter(isKnown); }',
      rebuilt('new Set', 'users'),
    ),
    reported(
      'a list around the function that builds it',
      'export function all(users: User[], ids: string[]) { function isKnown(id: string) { return «new Set(users).has(id); } for (const id of ids) { isKnown(id); } }',
      rebuilt('new Set', 'users'),
    ),
    reported(
      'the outer of two loops keeps the list',
      'export function all(users: User[], rows: Row[]) { for (const row of rows) { const known = «new Set(users); for (const id of row.ids) { known.has(id); } } }',
      rebuilt('new Set', 'users'),
    ),
  ],
});
