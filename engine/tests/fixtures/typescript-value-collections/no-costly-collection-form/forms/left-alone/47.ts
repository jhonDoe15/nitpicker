import { sum } from './sum';
const LEVELS = [{ level: 1, name: 'low' }, { level: 2, name: 'high' }];
export function report(input: Input) {
  const byId = new Map(input.users.map((user) => [user.id, user]));
  const rows = input.orders.map((order) => ({
    buyer: byId.get(order.userId)?.name,
    level: LEVELS.find((item) => item.level === order.level)?.name,
    main: order.lines.find((line) => line.id === order.mainLineId),
    store: input.stores.find(({ id }) => id === order.storeId)?.name,
  }));
  const best = input.orders.slice(0, 5).map((o) => input.stores.find((s) => s.id === o.storeId));
  const perUser = input.users.map((user) => ({
    user,
    total: sum(input.orders.filter((order) => order.userId === user.id)),
  }));
  return { rows, best, perUser };
}