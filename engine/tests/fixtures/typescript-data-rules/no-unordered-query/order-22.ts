import knex from 'knex';
export async function f1(db, id, n) { return db("users").where("id", id).limit(1); }
export async function f2(db, id, n) { return db("users").where("users.id", "=", id).andWhere({ active: true }).limit(1); }
export async function f3(db, id, n) { return db("users as u").where({ "u.id": id }).limit(1); }
export async function f4(db, id, n) { return db("posts").join("users", "users.id", "posts.user_id").where("posts.id", id).limit(1); }
export async function f5(db, id, n) { return db("users").where("id", ">", id).limit(1); }
export async function f6(db, id, n) { return db("users").where("user_id", id).limit(1); }
export async function f7(db, id, n) { return db("users").where("id", [id, n]).limit(1); }
export async function f8(db, id, n) { return db("users").where("id", id).orWhere("parent", id).limit(1); }
export async function f9(db, id, n) { return db("users").where("id", db.ref("parent")).limit(1); }
export async function f10(db, id, n) { const ids = await db("job").where({ on: false }).limit(n).pluck("id"); await db("job").whereIn("id", ids).del(); }
export async function f11(db, id, n) { const ids = await db("job").limit(n).select("id"); await db("job").where("on", n).update({ next: ids[0].id }); }
