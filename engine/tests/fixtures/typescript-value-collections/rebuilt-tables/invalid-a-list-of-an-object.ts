export const all = (scope: Scope, ids: string[]) => ids.filter((id) => new Set(scope.users).has(id));
