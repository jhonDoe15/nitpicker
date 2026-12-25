export function names(orders: Order[], users: User[]) {
  for (let i = 0; i < orders.length; i++) {
    for (let j = 0; j < users.length; j++) {
      if (orders[i]!.userId === users[j]!.id) {
        orders[i]!.userName = users[j]!.name;
      }
    }
  }
}