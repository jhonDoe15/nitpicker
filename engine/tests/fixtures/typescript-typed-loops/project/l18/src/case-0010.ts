import type { Knex } from 'knex';
import type { PrismaClient } from '@prisma/client';
import type { Repository } from 'typeorm';
import { chunkArray, claimNext } from './store';
declare const db: Knex;
declare const prisma: PrismaClient;
declare const users: Repository<{ id: string }>;
declare const ids: string[];
declare const rows: { id: string }[];
declare const size: number;
declare const signal: AbortSignal;
declare function use(value: unknown): void;

export async function run() { const list = chunkArray(ids, 500); for (const some of list) { for (const id of some) { await db('users').where({ id }).del(); } } }
