import _ from 'lodash';
export function table(orders: Order[], users: User[]) {
  return _.map(orders, (order) => _.find(users, (user) => user.id === order.userId));
}