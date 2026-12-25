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
export async function run() { declare const tenants: string[]; let offset = 0; while (true) { const found = await prisma.user.findMany({ where: { tenant: tenants[offset] }, skip: offset, take: 100 }); if (found.length === 0) break; await db('users').insert(found); offset += 100; } }
