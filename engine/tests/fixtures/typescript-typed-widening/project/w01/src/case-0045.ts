type User = { readonly name: string };
let isUser = (value: unknown): value is User => true;
export function f(user: User) { return isUser(user); }