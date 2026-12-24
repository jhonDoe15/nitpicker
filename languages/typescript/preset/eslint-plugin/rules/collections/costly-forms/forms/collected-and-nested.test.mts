import { expect, it } from 'vitest';
import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../no-costly-collection-form.mts';
import { listAsMap, nestedLookup, reported, silent } from './marked-cases.mts';

const tester = typescriptRuleTester();

tester.run('no-costly-collection-form: a list searched by key while it is collected', rule, {
  valid: [
    silent(
      'the collected list is sorted while it grows, so its order is used',
      `export function ranks(orders: Order[]) {
  const groups: Group[] = [];
  for (const order of orders) {
    const known = groups.find((item) => item.productId === order.productId);
    if (!known) groups.push({ productId: order.productId, total: 0 });
    groups.sort((a, b) => a.total - b.total);
  }
  return groups;
}`,
    ),
    silent(
      'the added item does not carry the compared key',
      `export function pick(orders: Order[]) {
  const picked: Picked[] = [];
  for (const order of orders) {
    if (!picked.some((item) => item.parentId === order.id)) picked.push({ parentId: order.parentId });
  }
  return picked;
}`,
    ),
    silent(
      'the key of a collected item changes later',
      `export function move(orders: Order[]) {
  const groups: Group[] = [];
  for (const order of orders) {
    const known = groups.find((item) => item.productId === order.productId);
    if (known) known.productId = order.nextId;
    else groups.push({ productId: order.productId, total: 0 });
  }
  return groups;
}`,
    ),
    silent(
      'a helper may change the collected list',
      `export function group(orders: Order[]) {
  const groups: Group[] = [];
  for (const order of orders) {
    if (!groups.some((item) => item.id === order.id)) groups.push({ id: order.id });
    prune(groups);
  }
  return groups;
}`,
    ),
    silent(
      'the items come from a list written out here',
      `export function group() {
  const groups: Group[] = [];
  for (const kind of ['open', 'paid', 'sent']) {
    if (!groups.some((item) => item.kind === kind)) groups.push({ kind });
  }
  return groups;
}`,
    ),
  ],
  invalid: [
    reported(
      'totals per key collected in forEach',
      `export function perProduct(orders: Order[]) {
  const groups: Group[] = [];
  orders.forEach((order) => {
    const group = «groups.find((item) => item.productId === order.productId);
    if (group) group.total += order.total;
    else groups.push({ productId: order.productId, total: order.total });
  });
  return groups;
}`,
      listAsMap('groups', 'productId'),
    ),
    reported(
      'rows joined in reduce',
      `export function join(rows: Row[]): Summary[] {
  return rows.reduce((all, { tag, ...row }) => {
    const known = «all.find((entry) => entry.id === row.id);
    if (known) known.tags.push(tag);
    else all.push({ id: row.id, tags: [tag] });
    return all;
  }, [] as Summary[]);
}`,
      listAsMap('all', 'id'),
    ),
    reported(
      'an item built in a variable before it is added',
      `export function unique(orders: Order[]) {
  const buyers: Buyer[] = [];
  for (const { userId } of orders) {
    if («buyers.some((buyer) => buyer.userId === userId)) continue;
    const buyer = { userId, since: today() };
    buyers.push(buyer);
  }
  return buyers;
}`,
      listAsMap('buyers', 'userId'),
    ),
    reported(
      'the position looked up before the item is replaced',
      `export function latest(events: Event[]) {
  const last: Last[] = [];
  for (const event of events) {
    const at = «last.findIndex((item) => item.key === event.key);
    if (at === -1) last.push({ key: event.key, event });
    else last[at] = { key: event.key, event };
  }
  return last;
}`,
      listAsMap('last', 'key'),
    ),
  ],
});

tester.run('no-costly-collection-form: a loop in a loop that only looks for a match', rule, {
  valid: [
    silent(
      'the inner list belongs to the element',
      `export function pay(orders: Order[]) {
  for (const order of orders) {
    for (const line of order.lines) {
      if (line.orderId === order.id) pay(line);
    }
  }
}`,
    ),
    silent(
      'every pair is used',
      `export function grid(rows: Row[], columns: Column[]) {
  for (const row of rows) {
    for (const column of columns) {
      if (row.key === column.key) mark(row, column);
      draw(row, column);
    }
  }
}`,
    ),
    silent(
      'pairs that do not match are used too',
      `export function grid(rows: Row[], columns: Column[]) {
  for (const row of rows) {
    for (const column of columns) {
      if (row.key === column.key) mark(row, column);
      else draw(row, column);
    }
  }
}`,
    ),
    silent(
      'the test is a range',
      `export function overlaps(bookings: Booking[], breaks: Break[]) {
  for (const booking of bookings) {
    for (const pause of breaks) {
      if (pause.start < booking.end) clash(booking, pause);
    }
  }
}`,
    ),
    silent(
      'the test reads only the inner item',
      `export function open(users: User[], orders: Order[]) {
  for (const user of users) {
    for (const order of orders) {
      if (order.status === 'open') tell(user, order);
    }
  }
}`,
    ),
    silent(
      'the inner list changes on a match',
      `export function take(users: User[], seats: Seat[]) {
  for (const user of users) {
    for (const seat of seats) {
      if (seat.userId === user.id) seats.splice(seats.indexOf(seat), 1);
    }
  }
}`,
    ),
    silent(
      'the inner list is written out here',
      `const KINDS = [{ key: 'open' }, { key: 'paid' }];
export function kinds(orders: Order[]) {
  for (const order of orders) {
    for (const kind of KINDS) {
      if (kind.key === order.status) count(kind);
    }
  }
}`,
    ),
    silent(
      'each pair of one list is compared once',
      `export function twins(users: User[]) {
  for (let i = 0; i < users.length; i += 1) {
    for (let j = i + 1; j < users.length; j += 1) {
      if (users[i]!.email === users[j]!.email) merge(users[i]!, users[j]!);
    }
  }
}`,
    ),
  ],
  invalid: [
    reported(
      'for...of in for...of',
      `export function pairs(users: User[], orders: Order[]) {
  const result = [];
  for (const user of users) {
    «for (const order of orders) {
      if (order.userId === user.id) {
        result.push([user, order]);
      }
    }
  }
  return result;
}`,
      nestedLookup('orders', 'userId'),
    ),
    reported(
      'a loop that stops at the match, in a callback',
      `export function names(orders: Order[], users: User[]) {
  const names = new Map();
  orders.forEach((order) => {
    «for (const user of users) {
      if (order.userId === user.id) {
        names.set(order.id, user.name);
        break;
      }
    }
  });
  return names;
}`,
      nestedLookup('users', 'id'),
    ),
    reported(
      'loops that count positions',
      `export function names(orders: Order[], users: User[]) {
  for (let i = 0; i < orders.length; i++) {
    «for (let j = 0; j < users.length; j++) {
      if (orders[i]!.userId === users[j]!.id) {
        orders[i]!.userName = users[j]!.name;
      }
    }
  }
}`,
      nestedLookup('users', 'id'),
    ),
    reported(
      'an inner loop that skips every item without a match',
      `export function neighbours(ids: string[], edges: Edge[], visit: Visit) {
  for (const id of ids) {
    «for (const edge of edges) {
      if (edge.source !== id) continue;
      visit(edge.target);
    }
  }
}`,
      nestedLookup('edges', 'source'),
    ),
    reported(
      'forEach in forEach',
      `export function pairs(users: User[], orders: Order[], link: Link) {
  users.forEach((user) => {
    «orders.forEach((order) => {
      if (order.userId === user.id) link(user, order);
    });
  });
}`,
      nestedLookup('orders', 'userId'),
    ),
  ],
});

const EXCEPTION = 'An exception fits only for a list that always stays a handful of items.';

it('says how to keep collected items and how to join two lists', () => {
  expect(rule.meta.messages).toMatchObject({
    listAsMap: `\`{{name}}\` is appended to and searched by \`{{key}}\`, so every search scans everything collected so far. Keep the items in a \`Map\` keyed by \`{{key}}\`: \`get\` to find and \`set\` to add (\`[...map.values()]\` gives the items back in insertion order). ${EXCEPTION}`,
    nestedLookup: `This loop walks all of \`{{name}}\` for every element only to find the items whose \`{{key}}\` matches. Build a \`Map\` keyed by \`{{key}}\` once, before the outer loop (\`Map.groupBy\` when several items can match), and use \`get\`. ${EXCEPTION}`,
  });
});
