export function attempt(orders: Order[], users: User[]) { while (true) { const out = []; for (const o of orders) { out.push(users.find((u) => u.id === o.userId)); } return out; } }
