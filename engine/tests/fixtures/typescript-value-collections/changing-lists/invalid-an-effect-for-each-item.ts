export const all = (users: User[], ids: string[]) => Effect.forEach(ids, (id) => save(new Set(users).has(id)));
