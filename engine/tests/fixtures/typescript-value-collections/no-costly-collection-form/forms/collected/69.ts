export function pairs(users: User[], orders: Order[], link: Link) {
  users.forEach((user) => {
    orders.forEach((order) => {
      if (order.userId === user.id) link(user, order);
    });
  });
}