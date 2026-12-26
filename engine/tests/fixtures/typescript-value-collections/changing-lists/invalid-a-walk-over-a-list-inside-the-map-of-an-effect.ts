export const all = (users: User[], ids: string[], saved: Effect<Row>) => Effect.map(saved, () => ids.map((id) => new Set(users).has(id)));
