import knex from 'knex';
export async function f1(db, id, n) { for (;;) { const rows = await db("a").select("id").whereNull("on").limit(n); if (rows.length === 0) break; for (const row of rows) await db("a").where("id", "=", row.id).delete(); } }
export async function f2(db, id, n) { const rows = await db.select("id").from("a").whereNull("on").limit(n); for (const row of rows) await db("a").update({ on: n }).where("id", row.id); }
export async function f3(db, id, n) { const rows = await db("a").select("id").whereNull("on").limit(n); for (const row of rows) await db("b").where("id", row.id).delete(); }
