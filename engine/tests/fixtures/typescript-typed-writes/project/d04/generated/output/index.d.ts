import $Public = runtime.Public;
import * as runtime from './library';
export type PrismaPromise<T> = $Public.PrismaPromise<T>;
export interface OrderDelegate {
  create(args: { data: object }): runtime.PrismaPromise<{ id: string }>;
}
export interface PrismaClient {
  $transaction<R>(work: (tx: Omit<PrismaClient, "$transaction">) => Promise<R>): Promise<R>;
  get order(): OrderDelegate;
  $executeRaw(text: TemplateStringsArray): Promise<number>;
}
export declare const PrismaClient: new () => PrismaClient;
export type Status = 'IN_REVIEW' | 'DONE';
