import Database from 'better-sqlite3';
const db = new Database('app.db');
export const remove = (keys: string[]) =>
  db.prepare(`DELETE FROM entry WHERE key IN (${keys.map(() => '?').join(', ')})`).run(...keys);
