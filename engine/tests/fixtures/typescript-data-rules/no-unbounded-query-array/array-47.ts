import knex from 'knex';
import { chunkArray } from './lists.ts';
export async function f1(rows: { id: string }[]) { const parts = chunkArray(rows, 500); for (const part of parts) { const ids = part.map((row) => row.id); await knex.raw(`update t set a = 1 where id in (${ids.map(() => '?').join(',')})`, ids); } }
