export const all = (scope: Scope, ids: string[]) => ids.filter((id) => { const users = scope.users; return new Set(users).has(id); });
