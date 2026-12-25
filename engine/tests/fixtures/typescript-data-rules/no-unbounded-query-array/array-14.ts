import { Pool } from 'pg';
const pool = new Pool();
export async function load(ids: string[]) {
  const places = ids.map((_, index) => `$${index + 1}`).join(', ');
  return pool.query(`SELECT id FROM users WHERE id IN (${places})`, ids);
}
