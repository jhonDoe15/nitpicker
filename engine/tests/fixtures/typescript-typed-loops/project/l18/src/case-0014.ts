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

export async function run() { let page = 0; let more = true; while (more) { const found = await prisma.user.findMany({ skip: page * 500, take: 500 }); use(found); more = found.length === 500; page += 1; } }
