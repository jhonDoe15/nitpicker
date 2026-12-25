import type { Knex } from 'knex';
export function chunkArray(rows: any[], size: number): any {
  return size > 0 ? [rows] : rows;
}
export async function claimNext(db: Knex) {
  return db('tasks').where({ claimed: false }).select('id');
}
