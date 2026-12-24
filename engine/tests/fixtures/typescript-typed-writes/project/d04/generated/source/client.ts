import type { OrderDelegate } from './models/Order';
export interface PrismaClient {
  $transaction<R>(work: (tx: Omit<PrismaClient, "$transaction">) => Promise<R>): Promise<R>;
  get order(): OrderDelegate;
  $executeRaw(text: TemplateStringsArray): Promise<number>;
}
export declare const PrismaClient: new () => PrismaClient;
export type Status = 'IN_REVIEW' | 'DONE';
