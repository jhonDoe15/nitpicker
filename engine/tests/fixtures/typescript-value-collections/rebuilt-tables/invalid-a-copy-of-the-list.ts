export const all = (users: User[], ids: string[]) => ids.filter((id) => new Set([...users]).has(id));
