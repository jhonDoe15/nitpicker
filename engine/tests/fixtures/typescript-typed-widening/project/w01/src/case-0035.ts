type User = { readonly name: string };
function isUser(value: unknown): value is User { return typeof value === "object" && value !== null; }
export function c(input: unknown, other: { id: number }) { return [isUser(input), isUser(other)]; }