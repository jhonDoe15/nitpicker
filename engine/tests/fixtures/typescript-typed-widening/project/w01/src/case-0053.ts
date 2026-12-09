type User = { readonly name: string };
function isUser(value: unknown): value is User { return typeof value === "object" && value !== null; }
const isNamed = (value: unknown): value is User => typeof value === "object";
const isShaped = function (value: unknown): value is User { return value !== null; };
export function c(user: User) { return isUser(user) && isNamed({ name: "a" }) && isShaped(user); }