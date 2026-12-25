import { inArray } from 'drizzle-orm';
import { chunk } from 'lodash';
async function part(db, list) {
  return db.select().from(users).where(inArray(users.id, list));
}
export async function f1(db, ids, more) {
  for (const some of chunk(ids, 9)) await part(db, some);
}
export async function f2(db, ids, more) {
  await part(db, ids.slice(0, 9));
  await part(db, ['a', 'b']);
}
export async function f3(db, ids, more) {
  await Promise.all(chunk(ids, 9).map((some) => part(db, some)));
}
export async function f4(db, ids, more) {
  await part(db, more ? ['a'] : ['a', 'b']);
}
export async function f5(db, ids, more) {
  for (const some of (0, lists.chunkIds)(ids)) await part(db, some);
}
export async function f6(db, ids, more) {
  return ids;
}
export async function f7(db, ids, more) {
  await part(db, ids);
}
export async function f8(db, ids, more) {
  await part(db, chunk);
}
export async function f9(db, ids, more) {
  await part(db, ids.slice(2, more.length));
}
export async function f10(db, ids, more) {
  await part(...chunk(ids, 9));
}
export async function f11(db, ids, more) {
  for (const some of ids) await part(db, some);
}
export async function f12(db, ids, more) {
  await Promise.all(ids.map((some) => part(db, some)));
}
export async function f13(db, ids, more) {
  await part(db, ids.slice(0, 9));
  return part;
}
