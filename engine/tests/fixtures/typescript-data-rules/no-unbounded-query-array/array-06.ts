import { Pool } from 'pg';
const pool = new Pool();
const CLOSED = ['done', 'cancelled'];
export const load = () =>
  pool.query(
    `SELECT id FROM orders WHERE state IN (${CLOSED.map((_, index) => `$${index + 1}`).join(', ')})`,
    CLOSED,
  );
