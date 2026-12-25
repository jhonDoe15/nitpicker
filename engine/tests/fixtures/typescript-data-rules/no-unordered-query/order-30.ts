import { Kysely } from 'kysely';
export async function f1(db, id) { return takeFirst(db, db.selectFrom("a").select("b").where("c", "=", id).limit(1)) !== undefined; }
export async function f2(db, id) { const rows = await runQuery(db, db.selectFrom("a").select("b").where("c", "=", id).limit(1)); if (rows.length === 0) throw id; }
export async function f3(db, id) { const { rows } = await db.executeQuery(db.selectFrom("a").select("b").where("c", "=", id).limit(1).compile()); return rows.length > 0; }
export async function f4(db, id) { return takeFirst(db, db.selectFrom("a").select("b").where("c", "=", id).limit(1)); }
export async function f5(db, id) { return takeFirst(db, db.selectFrom("a").select("b").where("c", "=", id).limit(1))?.b; }
export async function f6(db, id) { return Boolean(db.wrap(db.selectFrom("a").select("b").where("c", "=", id).limit(1))); }
