type User = { readonly name: string };
declare const isUser: (value: unknown) => value is User;
export function f(user: User) { return isUser(user); }