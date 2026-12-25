import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../no-accumulating-spread.mts';
import { reported, silent } from '../costly-forms/forms/test-support/marked-cases.mts';

const tester = typescriptRuleTester();
const property = (name: string) => ({ messageId: 'loopProperty', data: { name } });

tester.run('no-accumulating-spread: a copy written into a property', rule, {
  valid: [
    silent(
      'the property belongs to the element',
      `export function tag(users: User[]) {
  for (const user of users) user.tags = [...user.tags, 'seen'];
}`,
    ),
    silent(
      'one write for each call',
      `export class Batch {
  private items: Order[] = [];
  add(order: Order) { this.items = [...this.items, order]; }
}`,
    ),
    silent(
      'one new entry for each action of a reducer',
      `export function reducer(state: State, action: Action): State {
  return action.type === 'add' ? { ...state, items: [...state.items, action.item] } : state;
}`,
    ),
    silent(
      'the property starts again on every turn',
      `export function pages(view: View, pages: Page[]) {
  for (const page of pages) {
    view.rows = [];
    view.rows = [...view.rows, page.first];
  }
}`,
    ),
    silent(
      'the object has fixed keys',
      `export function run(state: State, steps: Step[]) {
  for (const step of steps) state.totals = { ...state.totals, last: step.id };
}`,
    ),
    silent(
      'the write leaves the loop',
      `export function first(state: State, users: User[]) {
  for (const user of users) {
    if (user.admin) {
      state.admins = [...state.admins, user];
      break;
    }
  }
}`,
    ),
    silent(
      'each turn copies another entry of the object',
      `export function mark(state: State, ids: string[]) {
  for (const id of ids) state.byId[id] = { ...state.byId[id], [state.key]: true };
}`,
    ),
  ],
  invalid: [
    reported(
      'a record filled by calls that run at the same time',
      `export async function access(slugs: string[], policyOf: PolicyOf) {
  const results: Results = { collections: {} };
  await Promise.all(
    slugs.map(async (slug) => {
      const policy = await policyOf(slug);
      results.collections = { «...results.collections, [slug]: policy };
    }),
  );
  return results;
}`,
      property('results.collections'),
    ),
    reported(
      'a field of the class',
      `export class Batch {
  private items: Order[] = [];
  addAll(orders: Order[]) {
    for (const order of orders) this.items = [«...this.items, order];
  }
}`,
      property('this.items'),
    ),
  ],
});

tester.run('no-accumulating-spread: a copy made by a callback or a named function', rule, {
  valid: [
    silent(
      'forEach starts the list again',
      `export function last(rows: Row[]) {
  let block: Row[] = [];
  rows.forEach((row) => {
    if (row.start) block = [];
    block = [...block, row];
  });
  return block;
}`,
    ),
    silent(
      'the named reducer changes the accumulator in place',
      `function add(all: Users, user: User) { all[user.id] = user; return all; }
export const byId = (users: User[]) => users.reduce(add, {});`,
    ),
    silent(
      'the named reducer keeps fixed keys',
      `const add = (sum: Sum, order: Order) => ({ ...sum, total: sum.total + order.total });
export const totals = (orders: Order[]) => orders.reduce(add, { total: 0 });`,
    ),
    silent(
      'the named function gets an index as well, as an inline callback with three parameters',
      `const add = (all: Row[], row: Row, index: number) => [...all, { ...row, index }];
export const rows = (list: Row[]) => list.reduce(add, []);`,
    ),
    silent(
      'the helper is called once',
      `function add(entries: Users, user: User) { return { ...entries, [user.id]: user }; }
export const withOwner = (entries: Users, owner: User) => add(entries, owner);`,
    ),
    silent(
      'the helper copies the element, not the result',
      `function add(order: Order, tag: string) { return { ...order, [tag]: true }; }
export function tagged(orders: Order[]) {
  let last;
  for (const order of orders) last = add(order, 'seen');
  return last;
}`,
    ),
  ],
  invalid: [
    reported(
      'a forEach callback that replaces the list',
      `export function emails(users: User[]) {
  let result: string[] = [];
  users.forEach((user) => {
    if (user.active) result = [«...result, user.email];
  });
  return result;
}`,
      { messageId: 'loopArray' },
    ),
    reported(
      'a reducer declared as a function',
      `function add(all: Users, user: User): Users {
  return { «...all, [user.id]: user };
}
export const byId = (users: User[]) => users.reduce(add, {});`,
      { messageId: 'reduceObject' },
    ),
    reported(
      'a reducer kept in a constant',
      `const add = (all: string[], user: User) => [«...all, user.id];
export const ids = (users: User[]) => users.reduce(add, []);`,
      { messageId: 'reduceArray' },
    ),
    reported(
      'a helper that returns the result with one more entry',
      `function add(entries: Users, user: User): Users {
  return { «...entries, [user.id]: user };
}
export function byId(users: User[]) {
  let entries: Users = {};
  for (const user of users) entries = add(entries, user);
  return entries;
}`,
      { messageId: 'loopObject' },
    ),
  ],
});

tester.run('no-accumulating-spread: loops with a few fixed turns', rule, {
  valid: [
    silent(
      'layers listed in the file',
      `const LAYERS = ['base', 'team', 'user'] as const;
export function settings(read: Read) {
  let merged = {};
  for (const layer of LAYERS) merged = { ...merged, ...read(layer) };
  return merged;
}`,
    ),
    silent(
      'layers listed in the loop',
      `export function settings(base: Settings, team: Settings) {
  let merged = {};
  for (const layer of [base, team]) merged = { ...merged, ...layer };
  return merged;
}`,
    ),
    silent(
      'layers merged with reduce',
      `export const settings = (base: Settings, team: Settings) =>
  [base, team].reduce((all, layer) => ({ ...all, ...layer }), {});`,
    ),
  ],
  invalid: [
    reported(
      'a list that spreads another list has no fixed length',
      `export function settings(base: Settings, layers: Settings[]) {
  let merged = {};
  for (const layer of [base, ...layers]) merged = { «...merged, ...layer };
  return merged;
}`,
      { messageId: 'loopObject' },
    ),
  ],
});
