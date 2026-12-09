type User = { readonly name: string };
function isUser(value: User | undefined): value is User { return value !== undefined; }
export function e(user: User) { return isUser(user); }