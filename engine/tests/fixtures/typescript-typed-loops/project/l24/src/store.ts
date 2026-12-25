import type { Knex } from 'knex';
export function chunk<T>(rows: readonly T[], size: number): any {
  return size > 0 ? [rows] : rows;
}
export async function claimNext(db: Knex): Promise<any> {
  return db('tasks').where({ claimed: false }).select('id');
}
export async function fetchRemote(db: Knex, page: object): Promise<{ list: any[] }> {
  return { list: await db('remote').where(page).select('id') };
}
