class Map { constructor(readonly list: unknown[]) {} get(id: string) { return id; } }
export const all = (users: User[], ids: string[]) => ids.map((id) => new Map(users).get(id));
