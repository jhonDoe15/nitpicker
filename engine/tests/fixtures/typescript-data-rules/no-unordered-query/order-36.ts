import knex from 'knex';
export async function f1(db, kind, n) { const ids = await db("job").where({ kind }).limit(n).pluck("id"); await db("job").whereIn("id", ids).update("kind", n); }
