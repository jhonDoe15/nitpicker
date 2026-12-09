type User = { readonly name: string };
type Admin = { readonly level: number };
function isUser(value: unknown): value is User { return typeof value === "object" && value !== null; }
export function d(account: User | Admin) { return isUser(account); }