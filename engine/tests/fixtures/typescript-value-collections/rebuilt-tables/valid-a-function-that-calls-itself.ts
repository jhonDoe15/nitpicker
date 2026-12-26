export function walk(users: User[], id: string): boolean { return new Set(users).has(id) || walk(users, `${id}x`); }
