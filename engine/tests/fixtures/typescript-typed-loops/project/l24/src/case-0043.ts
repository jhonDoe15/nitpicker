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
export async function run() { let offset = 0; while (true) { const { list } = await fetchRemote(db, { offset, limit: 100 }); if (list.length === 0) break; await db('users').insert(list); offset = offset + list.length; } }
