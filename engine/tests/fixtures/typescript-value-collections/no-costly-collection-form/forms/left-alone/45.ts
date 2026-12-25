import _ from 'lodash';
export function main(orders: Order[]) {
  return orders.map((order) => _.find(order.lines, { id: order.mainLineId }));
}