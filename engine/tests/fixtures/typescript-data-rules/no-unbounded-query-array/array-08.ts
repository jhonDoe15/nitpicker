import Database from 'better-sqlite3';
const db = new Database('app.db');
export function load(ids: string[]) {
  const part = ids.slice(0, 500);
  const places = part.map(() => '?').join(', ');
  return db.prepare(`SELECT id FROM users WHERE id IN (${places})`).all(...part);
}
