import { eq, inArray } from 'drizzle-orm';
import { db, orders, users } from './db.ts';
export async function f1(id, n) {
  const rows = await db.select().from(orders).where(eq(orders.on, true)).limit(n);
  return db
    .select()
    .from(users)
    .where(
      inArray(
        users.id,
        rows.map((row) => row.id),
      ),
    );
}
export async function f2(id, n) {
  const query = db.select().from(orders).where(eq(orders.on, true)).limit(5);
  const rows = await query;
  return db
    .select()
    .from(users)
    .where(inArray(users.id, rows.map(idOf)));
}
export async function f3(id, n) {
  const ids = (await db.select().from(orders).where(eq(orders.on, true)).limit(5))
    .filter(Boolean)
    .map(idOf);
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f4(id, n) {
  const rows = (await db.select().from(orders).where(eq(orders.on, true)).limit(5)) ?? [];
  return db
    .select()
    .from(users)
    .where(inArray(users.id, Array.from(new Set(rows))));
}
export async function f5(id, n) {
  const rows = n ? await db.select().from(orders).where(eq(orders.on, true)).limit(5) : [];
  return db.select().from(users).where(inArray(users.id, rows));
}
export async function f6(id, n) {
  const rows = n ? [] : await db.select().from(orders).where(eq(orders.on, true)).limit(5);
  return db.select().from(users).where(inArray(users.id, rows));
}
export async function f7(id, n) {
  const [rows, total] = await Promise.all([
    db.select().from(orders).where(eq(orders.on, true)).limit(5),
    db.$count(orders),
  ]);
  return db
    .select()
    .from(users)
    .where(inArray(users.id, rows.map(idOf)));
}
export async function f8(id, n) {
  const options = { take: 20 };
  const rows = await db.order.findMany(options);
  return db
    .select()
    .from(users)
    .where(inArray(users.id, rows.map(idOf)));
}
export async function f9(id, n) {
  const rows = await db.order.findAll({ where: { id }, limit: n });
  return db.select().from(users).where(inArray(users.id, rows));
}
export async function f10(id, n) {
  const ids = (await db.select().from(orders).where(eq(orders.on, true)).limit(undefined)).map(
    idOf,
  );
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f11(id, n) {
  const ids = (await db.select().from(orders).where(eq(orders.on, true)).limit(null)).map(idOf);
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f12(id, n) {
  const ids = (await db.select().from(orders).where(eq(orders.on, true)).limit()).map(idOf);
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f13(id, n) {
  const ids = (await db.select().from(orders).where(eq(orders.on, true)).limit(n.length)).map(idOf);
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f14(id, n) {
  const ids = (
    await db
      .select()
      .from(orders)
      .where(eq(orders.on, true))
      .limit((eb) => eb.x)
  ).map(idOf);
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f15(id, n) {
  const ids = (await db.select().from(orders).where(eq(orders.on, true)).limit(5)).flatMap(itemsOf);
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f16(id, n) {
  const ids = await db.select().from(orders).where(eq(orders.on, true)).limit(5).then(itemsOf);
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f17(id, n) {
  const { ids } = await db.select().from(orders).where(eq(orders.on, true)).limit(5);
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f18(id, n) {
  let ids = await db.select().from(orders).where(eq(orders.on, true)).limit(5);
  ids = [...ids, ...n];
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f19(id, n) {
  const [ids] = await Promise.race([db.select().from(orders).where(eq(orders.on, true)).limit(5)]);
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f20(id, n) {
  const [, ids] = await Promise.all([
    db.select().from(orders).where(eq(orders.on, true)).limit(5),
    db.select().from(orders).where(eq(orders.on, true)),
  ]);
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f21(id, n) {
  const [, ...ids] = await Promise.all([
    db.select().from(orders).where(eq(orders.on, true)).limit(5),
  ]);
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f22(id, n) {
  const ids = (await db.order.findMany({ ...n })).map(idOf);
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f23(id, n) {
  const ids = n || (await db.select().from(orders).where(eq(orders.on, true)).limit(5));
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f24(id, n) {
  const ids = (await db.order.findMany(n)).map(idOf);
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f25(id, n) {
  const { [n]: ids } = await db.select().from(orders).where(eq(orders.on, true)).limit(5);
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f26(id, n) {
  const ids = n ? await db.select().from(orders).where(eq(orders.on, true)).limit(5) : id;
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f27(id, n) {
  return db.select().from(users).where(inArray(users.id, n[id]));
}
export async function f28(id, n) {
  const ids = n ? ['a'] : id ? ['b'] : ['a', 'b'];
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f29(id, n) {
  return db
    .select()
    .from(users)
    .where(inArray(users.id, [...lists.ADMIN_ROLES]));
}
export async function f30(id, n) {
  return db
    .select()
    .from(users)
    .where(inArray(users.id, lists.ROLES.map(idOf)));
}
export async function f31(id, n) {
  for (const ids of (0, lists.chunkIds)(n)) {
    return db.select().from(users).where(inArray(users.id, ids));
  }
}
export async function f32(id, n) {
  for (const ids of (0, chunk_1.default)(n, 9)) {
    return db.select().from(users).where(inArray(users.id, ids));
  }
}
export async function f33(id, n) {
  const ids = n ? ['a'] : id;
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f34(id, n) {
  for (const ids of (0, lists.default)(n, 9)) {
    return db.select().from(users).where(inArray(users.id, ids));
  }
}
export async function f35(id, n) {
  for (const ids of (0, chunk)(n, 9)) {
    return db.select().from(users).where(inArray(users.id, ids));
  }
}
export async function f36(id, n) {
  const IDS = await load(n);
  return db.select().from(users).where(inArray(users.id, IDS));
}
export async function f37(id, n) {
  return db.select().from(users).where(inArray(users.id, lists.Roles));
}
export async function f38(id, n) {
  return db.select().from(users).where(inArray(users.id, IDS.ids));
}
