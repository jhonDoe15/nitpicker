type User = { readonly name: string };
function isUser({ name }: { name: string }): value is User { return name === ""; }
export function f(user: User) { return isUser(user); }