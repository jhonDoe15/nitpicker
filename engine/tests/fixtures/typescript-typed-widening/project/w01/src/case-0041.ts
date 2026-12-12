type User = { readonly name: string };
function isUser(value: unknown): asserts value is User { return; }
export function f(user: User) { return isUser(user); }