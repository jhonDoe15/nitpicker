type User = { readonly name: string };
function isUser(value: unknown, extra?: number): value is User { return extra === undefined; }
export function f(user: User) { return isUser(user); }