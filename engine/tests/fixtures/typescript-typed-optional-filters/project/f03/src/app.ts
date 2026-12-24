import type { Repository } from 'typeorm';
import type { MongoRepository } from 'typeorm/repository/MongoRepository';
import type { User } from './entities';
type Rows = Promise<{ id: string; ownerId?: string }[]>;
interface Model {
  findFirst(args: object): Rows; findMany(args?: object): Rows; count(args: object): Promise<number>;
  deleteMany(args: object): Rows; updateMany(args: object): Rows; findUnique(args: object): Rows;
}
export interface Client { $queryRaw(sql: string): Promise<unknown>; post: Model }
export declare const db: Client & { $transaction<T>(work: (tx: Client) => Promise<T>): Promise<T> };
export declare const search: { post: Model };
export declare const users: Repository<User>;
export declare const events: MongoRepository<User>;
export type Session = { user?: { id?: string; email: string } };
export declare function getSession(): Promise<Session | null>;
export declare function currentUserId(): Promise<string | null>;
export declare function load(id: string): Promise<{ ref?: string; email?: string }>;
export declare const pinnedId: string | undefined;
export declare function ownerScope(): string | undefined;
export declare function ensureId(session: Session | null): void;
export declare function redirectTo(to: { href: string }): never;
export declare const nav: { leave: typeof redirectTo };
export declare function hasAccess(user: object | null | undefined): boolean;
export declare function checkoutCart(session: Session | null): void;
export declare function log(text: unknown): void;
export declare function signedIn(): Promise<{ data: { user?: { id?: string } }; error: Error | null }>;
export interface Context { req: { valid(from: string): { id?: string }; param(name: string): string | undefined } }
export interface Request {
  user?: { id: string }; query: { id?: string }; get(name: string): string | undefined;
}
