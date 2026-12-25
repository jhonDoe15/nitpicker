export const all = (users: User[], ids: string[], saved: Effect<Row>) => ids.map((id) => Effect.map(saved, () => new Set(users).has(id)));
