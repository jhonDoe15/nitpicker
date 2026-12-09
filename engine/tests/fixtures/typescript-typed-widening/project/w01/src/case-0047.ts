type User = { readonly name: string };
import { isUser } from './none';
export function f(user: User) { return isUser(user); }