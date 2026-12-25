export const all = (a: User[], b: User[], ids: string[]) => ids.map((id) => new Set([...a, ...b]).has(id));
