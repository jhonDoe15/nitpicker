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
export async function run() { let page = 1; while (page <= total) { await prisma.user.findMany({ skip: (page - 1) * 500, take: 500 }); page++; } }
