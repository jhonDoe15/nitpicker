type User = { readonly name: string };
function isUser(value: unknown): this is User { return true; }
export function f(user: User) { return isUser(user); }