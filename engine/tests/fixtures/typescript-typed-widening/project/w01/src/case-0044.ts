type User = { readonly name: string };
const isUser = makeGuard();
export function f(user: User) { return isUser(user); }