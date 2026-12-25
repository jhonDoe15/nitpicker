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
export async function run() { const pages = Math.ceil(total / 500); for (let page = 0; page < pages; page += 1) { const found = await prisma.user.findMany({ skip: page * 500, take: 500 }); use(found); } }
