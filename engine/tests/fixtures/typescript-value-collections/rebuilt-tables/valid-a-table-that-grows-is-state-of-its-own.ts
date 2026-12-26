export const all = (users: User[], ids: string[]) => ids.map((id) => { const seen = new Set(users); seen.add(id); return seen.has(id); });
