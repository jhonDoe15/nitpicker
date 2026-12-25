export const all = (users: Effect<User[]>, saved: Effect<Row>) => Effect.flatMap(users, (list) => Effect.map(saved, (row) => new Set(list).has(row.id)));
