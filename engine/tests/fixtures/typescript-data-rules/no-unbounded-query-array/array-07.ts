import Database from 'better-sqlite3';
const db = new Database('app.db');
export function insert(row: Record<string, string>) {
  const columns = Object.keys(row);
  const places = columns.map(() => '?').join(', ');
  db.prepare(`INSERT INTO users (${columns.join(', ')}) VALUES (${places})`).run(...Object.values(row));
}
