import { Kysely } from 'kysely';
export async function f1(db, id, n) { const row = await db.selectFrom("file").selectAll().where("n", "=", n).limit(1).executeTakeFirst(); return row.length; }
export async function f2(db, id, n) { return db.selectFrom("user as u").selectAll().where("u.id", "=", id).limit(1).execute(); }
export async function f3(db, id, n) { return db.selectFrom("user").selectAll().where((eb) => eb.and([eb("on", "=", true), eb("id", "=", id)])).limit(1).execute(); }
export async function f4(db, id, n) { return db.selectFrom("user").selectAll().where((eb) => { return eb("id", "=", id); }).limit(1).execute(); }
export async function f5(db, id, n) { return db.selectFrom("user").selectAll().where((eb) => eb.or([eb("on", "=", true), eb("id", "=", id)])).limit(1).execute(); }
export async function f6(db, id, n) { return db.selectFrom("user").selectAll().where((eb) => { log(id); return eb("id", "=", id); }).limit(1).execute(); }
export async function f7(db, id, n) { await db.deleteFrom("job").where("id", "in", db.selectFrom("job").select("id").limit(n)).execute(); }
export async function f8(db, id, n) { const batch = db.selectFrom("job").select("id").limit(n); await db.deleteFrom("job").where("id", "in", batch).execute(); }
export async function f9(db, id, n) { await db.deleteFrom("job").where("id", "not in", db.selectFrom("job").select("id").limit(n)).execute(); }
export async function f10(db, id, n) { await db.deleteFrom("job").where("id", "in", db.selectFrom("job").select("parent_id").limit(n)).execute(); }
