
/**
 * Client
**/

import * as runtime from '../js/runtime/library.js';
import $Types = runtime.Types // general types
import $Public = runtime.Types.Public

export type PrismaPromise<T> = runtime.Types.Public.PrismaPromise<T>

export class PrismaClient {
  $transaction<R>(work: (tx: Prisma.TransactionClient) => Promise<R>): Promise<R>;
  get order(): Prisma.OrderDelegate;
}
export namespace Prisma {
  type TransactionClient = Omit<PrismaClient, '$transaction'>;
  interface OrderDelegate {
  create(args: object): PrismaPromise<{ id: string }>;
  findUnique(args: object): PrismaPromise<{ id: string } | null>;
  findFirst(args: object): PrismaPromise<{ id: string } | null>;
  findMany(args?: object): PrismaPromise<{ id: string }[]>;
  count(args?: object): PrismaPromise<number>;
  }
}
