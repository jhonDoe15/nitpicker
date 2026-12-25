const KINDS = [{ key: 'open' }, { key: 'paid' }];
export function kinds(orders: Order[]) {
  for (const order of orders) {
    for (const kind of KINDS) {
      if (kind.key === order.status) count(kind);
    }
  }
}