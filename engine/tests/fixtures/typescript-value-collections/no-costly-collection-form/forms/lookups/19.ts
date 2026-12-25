import { filter } from 'lodash-es';
export function table(users: User[], orders: Order[]) {
  return users.map((user) => filter(orders, ['userId', user.id]));
}