export function run(db) { const rows = db.query(); return rows.pipe(sink).pipe(other); }
