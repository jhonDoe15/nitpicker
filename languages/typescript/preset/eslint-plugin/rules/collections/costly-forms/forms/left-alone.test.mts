import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../no-costly-collection-form.mts';
import { group, lookup, reported, silent } from './test-support/marked-cases.mts';

const tester = typescriptRuleTester();

tester.run('no-costly-collection-form: few items or few turns', rule, {
  valid: [
    silent(
      'a short list written out in the file, read in forEach',
      `const STATUSES = [{ key: 'open', label: 'Open' }, { key: 'paid', label: 'Paid' }];
export function labels(orders: Order[], show: Show) {
  orders.forEach((order) => show(STATUSES.find((item) => item.key === order.status)?.label));
}`,
    ),
    silent(
      'the same list marked as constant',
      `const STATUSES = [{ key: 'open', label: 'Open' }, { key: 'paid', label: 'Paid' }] as const;
export const labels = (orders: Order[]) =>
  orders.map((order) => STATUSES.find((item) => item.key === order.status)?.label);`,
    ),
    silent(
      'a list written out in the function',
      `export function labels(orders: Order[]) {
  const statuses: Status[] = [{ key: 'open', label: 'Open' }];
  return orders.map((order) => statuses.some((item) => item.key === order.status));
}`,
    ),
    silent(
      'only the first three elements are looked up',
      `export function preview(orders: Order[], users: User[]) {
  return orders.slice(0, 3).map((order) => users.find((user) => user.id === order.userId)?.name);
}`,
    ),
    silent(
      'the loop runs over a list written out in the file',
      `const ROLES = ['owner', 'editor'];
export function leads(users: User[]) {
  return ROLES.map((role) => users.find((user) => user.role === role));
}`,
    ),
    silent(
      'the loop has a fixed number of turns',
      `export function podium(ranks: Rank[]) {
  const podium = [];
  for (let place = 1; place <= 3; place += 1) {
    podium.push(ranks.find((rank) => rank.place === place));
  }
  return podium;
}`,
    ),
    silent(
      'the callback of the search does more than compare',
      `export function known(ids: string[], seen: Trace) {
  const names = [];
  for (const id of ids) names.push(id);
  return ids.filter((id) => names.some((name) => { seen.push(name); return name === id; }));
}`,
    ),
    silent(
      'the search runs once, because the loop ends with it',
      `export function firstOpen(orders: Order[], users: User[]) {
  for (const order of orders) {
    if (order.open) return users.find((user) => user.id === order.userId);
  }
  return undefined;
}`,
    ),
    silent(
      'the search runs once, because the loop throws with it',
      `export function check(orders: Order[], users: User[]) {
  for (const order of orders) {
    if (order.total < 0) {
      const user = users.find((item) => item.id === order.userId);
      throw new Error(\`wrong total for \${user?.name}\`);
    }
  }
}`,
    ),
  ],
  invalid: [
    reported(
      'the number of looked up elements is not known',
      `export function preview(orders: Order[], users: User[], count: number) {
  return orders.slice(0, count).map((order) => «users.find((user) => user.id === order.userId));
}`,
      lookup('users', 'find', 'id'),
    ),
    reported(
      'a list built from other lists is not written out',
      `export function all(orders: Order[], staff: User[], guests: User[]) {
  const users = [...staff, ...guests];
  return orders.map((order) => «users.find((user) => user.id === order.userId));
}`,
      lookup('users', 'find', 'id'),
    ),
  ],
});

tester.run('no-costly-collection-form: lists that may differ on every turn', rule, {
  valid: [
    silent(
      'the element has its own list',
      `export function prices(orders: Order[]) {
  return orders.map((order) => order.lines.find((line) => line.id === order.mainLineId));
}`,
    ),
    silent(
      'the values of a map that belongs to the element',
      `export function prices(orders: Order[]) {
  return orders.map((order) => Object.values(order.lines).find((line) => line.id === order.main));
}`,
    ),
    silent(
      'the property grows in the loop',
      `export function sync(state: State, events: Event[]) {
  for (const event of events) {
    if (!state.users.some((user) => user.id === event.userId)) state.users.push(load(event));
  }
}`,
    ),
    silent(
      'the property is replaced in the loop',
      `export function sync(state: State, events: Event[]) {
  for (const event of events) {
    use(state.users.find((user) => user.id === event.userId));
    state.users = next(event);
  }
}`,
    ),
    silent(
      'a helper receives the object and may change the property',
      `export async function sync(state: State, events: Event[]) {
  for (const event of events) {
    await refresh(state);
    use(state.users.find((user) => user.id === event.userId));
  }
}`,
    ),
    silent(
      'the object itself is replaced',
      `export function walk(state: State, events: Event[]) {
  for (const event of events) {
    use(state.users.find((user) => user.id === event.userId));
    state = state.next;
  }
}`,
    ),
    silent(
      'the fallback is another call',
      `export function table(orders: Order[], users: User[] | null) {
  return orders.map((order) => (users ?? load(order)).find((user) => user.id === order.userId));
}`,
    ),
    silent(
      'a method called in the loop may fill the field again',
      `export class PriceList {
  private products: Product[] = [];
  private refill(): void {
    this.products = read();
  }
  total(orders: Order[]): void {
    for (const order of orders) {
      this.refill();
      use(this.products.find((product) => product.id === order.productId));
    }
  }
}`,
    ),
    silent(
      'other code may fill the field while the loop waits',
      `export class PriceList {
  private products: Product[] = [];
  fill(products: Product[]): void {
    this.products = products;
  }
  async total(orders: Order[]): Promise<void> {
    for (const order of orders) {
      await save(this.products.find((product) => product.id === order.productId));
    }
  }
}`,
    ),
  ],
  invalid: [],
});

tester.run('no-costly-collection-form: comparisons a map cannot answer', rule, {
  valid: [
    silent(
      'a key and a range',
      `export function rates(orders: Order[], rates: Rate[]) {
  return orders.map((order) => rates.find((r) => r.code === order.code && r.from <= order.day));
}`,
    ),
    silent(
      'one key or another',
      `export function owners(orders: Order[], users: User[]) {
  return orders.map((o) => users.find((user) => user.id === o.userId || user.email === o.email));
}`,
    ),
    silent(
      'the key depends on the other side',
      `export function owners(orders: Order[], users: User[]) {
  return orders.map((order) => users.find((user) => user.name.slice(0, order.size) === order.name));
}`,
    ),
    silent(
      'the parameter is a default for a missing key',
      `export function owners(orders: Order[], users: User[]) {
  return orders.map((order) => users.find(({ id = order.userId }) => id === order.userId));
}`,
    ),
    silent(
      'a find of another library',
      `import { find } from './tree';
export function owners(orders: Order[], users: Tree) {
  return orders.map((order) => find(users, { id: order.userId }));
}`,
    ),
    silent(
      'lodash find on the element itself',
      `import _ from 'lodash';
export function main(orders: Order[]) {
  return orders.map((order) => _.find(order.lines, { id: order.mainLineId }));
}`,
    ),
    silent(
      'a list of unknown size that comes in as a parameter, tested for one value',
      `export function visible(users: User[], roles: string[]) {
  return users.filter((user) => roles.includes(user.role));
}`,
    ),
  ],
  invalid: [],
});

tester.run('no-costly-collection-form: good and bad code in one file', rule, {
  valid: [],
  invalid: [
    reported(
      'a report service',
      `import { sum } from './sum';
const LEVELS = [{ level: 1, name: 'low' }, { level: 2, name: 'high' }];
export function report(input: Input) {
  const byId = new Map(input.users.map((user) => [user.id, user]));
  const rows = input.orders.map((order) => ({
    buyer: byId.get(order.userId)?.name,
    level: LEVELS.find((item) => item.level === order.level)?.name,
    main: order.lines.find((line) => line.id === order.mainLineId),
    store: «input.stores.find(({ id }) => id === order.storeId)?.name,
  }));
  const best = input.orders.slice(0, 5).map((o) => input.stores.find((s) => s.id === o.storeId));
  const perUser = input.users.map((user) => ({
    user,
    total: sum(«input.orders.filter((order) => order.userId === user.id)),
  }));
  return { rows, best, perUser };
}`,
      lookup('input.stores', 'find', 'id'),
      group('input.orders', 'userId'),
    ),
  ],
});
