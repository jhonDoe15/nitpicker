import { Pool } from 'pg';
const pool = new Pool();
export const load = (ids: string[]) => pool.query('SELECT id FROM users WHERE id = ANY($1)', [ids]);
