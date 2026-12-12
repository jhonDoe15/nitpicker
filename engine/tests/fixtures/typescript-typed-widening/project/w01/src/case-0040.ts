type User = { readonly name: string };
function isUser(value: unknown): boolean { return value !== undefined; }
export function f(user: User) { return isUser(user); }