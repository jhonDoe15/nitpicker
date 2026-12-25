import type { Knex } from 'knex';
import type { PrismaClient } from '@prisma/client';
import { chunk, claimNext, fetchRemote } from './store';
declare const db: Knex;
declare const prisma: PrismaClient;
declare const _: any;
declare const ids: string[];
declare const rows: { id: string }[];
declare const total: number;
declare const signal: AbortSignal;
declare function use(value: unknown): void;
export async function run() { for (const part of chunk(ids, 500)) { const found = await db('users').whereIn('id', part); const orders = await db('orders').whereIn('userId', found); await db('items').whereIn('orderId', orders).del(); } }
