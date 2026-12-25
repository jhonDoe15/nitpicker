import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../no-costly-collection-form.mts';
import { group, lookup, reported, scan } from './test-support/marked-cases.mts';

const tester = typescriptRuleTester();

tester.run('no-costly-collection-form: where the searched list comes from', rule, {
  valid: [],
  invalid: [
    reported(
      'a list that is a property of a parameter',
      `export function table(input: { orders: Order[]; users: User[] }) {
  return input.orders.map((order) => «input.users.find((user) => user.id === order.userId)?.name);
}`,
      lookup('input.users', 'find', 'id'),
    ),
    reported(
      'a list two properties deep that is only read',
      `export async function split(ids: string[], load: Load, result: Result) {
  const translations = await load(ids);
  return translations.filter((item) => «result.rows.created.some((row) => row.id === item.id));
}`,
      lookup('result.rows.created', 'some', 'id'),
    ),
    reported(
      'a filter on a property for each parent',
      `export function menu(data: Menu) {
  for (const category of data.categories) {
    show(category.title, «data.products.filter((product) => product.categoryId === category.id));
  }
}`,
      group('data.products', 'categoryId'),
    ),
    reported(
      'a list with an empty list as fallback',
      `export function table(orders: Order[], users: User[] | null) {
  return orders.map((order) => «(users ?? []).find((user) => user.id === order.userId));
}`,
      lookup('(users ?? [])', 'find', 'id'),
    ),
    reported(
      'the same fallback written with ||',
      `export function table(orders: Order[], users?: User[]) {
  return orders.map((order) => «(users || []).some((user) => user.id === order.userId));
}`,
      lookup('(users || [])', 'some', 'id'),
    ),
    reported(
      'the values of an unchanged object',
      `export function owners(orders: Order[], usersByEmail: Record<string, User>) {
  return orders.map((order) => «Object.values(usersByEmail).find((user) => user.id === order.userId));
}`,
      lookup('Object.values(usersByEmail)', 'find', 'id'),
    ),
    reported(
      'the values of an unchanged map',
      `export function owners(orders: Order[], sessions: Map<string, User>) {
  const found = [];
  for (const order of orders) {
    found.push(«[...sessions.values()].find((user) => user.id === order.userId));
  }
  return found;
}`,
      lookup('[...sessions.values()]', 'find', 'id'),
    ),
    reported(
      'a private field that another method fills',
      `export class PriceList {
  private products: Product[] = [];
  load(products: Product[]): void {
    this.products = products;
  }
  total(orders: Order[]): number {
    let total = 0;
    for (const order of orders) {
      total += «this.products.find((product) => product.id === order.productId)?.price ?? 0;
    }
    return total;
  }
}`,
      lookup('this.products', 'find', 'id'),
    ),
    reported(
      'ids mapped again for every element',
      `export function added(before: User[], after: User[]) {
  return after.filter((user) => !«before.map((old) => old.id).includes(user.id));
}`,
      scan('before.map((old) => old.id)', 'includes', 'user.id'),
    ),
    reported(
      'ids kept by useMemo',
      `import { useMemo } from 'react';
export function useSuggestions(users: User[], pending: Invite[]) {
  const pendingIds = useMemo(() => pending.map((invite) => invite.userId), [pending]);
  return useMemo(() => users.filter((user) => !«pendingIds.includes(user.id)), [users, pendingIds]);
}`,
      scan('pendingIds', 'includes', 'user.id'),
    ),
  ],
});

tester.run('no-costly-collection-form: how the key is compared', rule, {
  valid: [],
  invalid: [
    reported(
      'the key taken out of the item in the parameter',
      `export function table(orders: Order[], users: User[]) {
  return orders.map((order) => «users.find(({ id }) => id === order.userId)?.name);
}`,
      lookup('users', 'find', 'id'),
    ),
    reported(
      'the key taken out under another name',
      `export function table(orders: Order[], users: User[]) {
  return orders.map(({ userId }) => «users.find(({ id: candidate }) => candidate === userId)?.name);
}`,
      lookup('users', 'find', 'id'),
    ),
    reported(
      'two keys that must both match',
      `export function stocked(lines: Line[], products: Product[]) {
  return lines.map((line) =>
    «products.find((item) => item.sku === line.sku && line.store === item.stock.store),
  );
}`,
      lookup('products', 'find', 'sku and stock.store'),
    ),
    reported(
      'a filter by two keys',
      `export function sections(shelves: Shelf[], books: Book[]) {
  return shelves.map((shelf) => «books.filter((b) => b.room === shelf.room && b.row === shelf.row));
}`,
      group('books', 'room and row'),
    ),
    reported(
      'a key in one letter case',
      `export function names(orders: Order[], users: User[]) {
  const names = [];
  for (const order of orders) {
    const email = order.email.toLowerCase();
    names.push(«users.find((user) => user.email.toLowerCase() === email)?.name);
  }
  return names;
}`,
      lookup('users', 'find', 'email.toLowerCase()'),
    ),
    reported(
      'dates compared as text',
      `export function slots(times: Date[], seats: Seat[]) {
  return times.map((time) => «seats.some((seat) => seat.start.toISOString() === time.toISOString()));
}`,
      lookup('seats', 'some', 'start.toISOString()'),
    ),
  ],
});

tester.run('no-costly-collection-form: which code repeats or searches', rule, {
  valid: [],
  invalid: [
    reported(
      'a filter in a while loop that counts up',
      `export function each(orders: Order[], lines: Line[]) {
  let i = 0;
  while (i < orders.length) {
    use(«lines.filter((line) => line.orderId === orders[i]!.id));
    i += 1;
  }
}`,
      group('lines', 'orderId'),
    ),
    reported(
      'lodash find with a callback',
      `import _ from 'lodash';
export function table(orders: Order[], users: User[]) {
  return _.map(orders, (order) => «_.find(users, (user) => user.id === order.userId));
}`,
      lookup('users', 'find', 'id'),
    ),
    reported(
      'lodash find with an object',
      `import find from 'lodash/find';
export function table(orders: Order[], users: User[]) {
  return orders.map((order) => «find(users, { id: order.userId }));
}`,
      lookup('users', 'find', 'id'),
    ),
    reported(
      'lodash filter with a key and a value',
      `import { filter } from 'lodash-es';
export function table(users: User[], orders: Order[]) {
  return users.map((user) => «filter(orders, ['userId', user.id]));
}`,
      group('orders', 'userId'),
    ),
    reported(
      'the first of a sorted list that is called',
      'export function run(handlers: Handler[]) { «[...handlers].sort((a, b) => a.rank - b.rank)[0]?.(); }',
      { messageId: 'sortForExtreme', data: { method: 'sort' } },
    ),
  ],
});
