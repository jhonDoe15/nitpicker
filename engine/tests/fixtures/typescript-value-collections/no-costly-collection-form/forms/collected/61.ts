export function open(users: User[], orders: Order[]) {
  for (const user of users) {
    for (const order of orders) {
      if (order.status === 'open') tell(user, order);
    }
  }
}