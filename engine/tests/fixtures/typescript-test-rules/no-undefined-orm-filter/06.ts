import { afterAll, beforeAll, before, after, it, expect } from 'vitest';
import assert from 'node:assert';
import { db } from './db';

let a: string;
let b: string;
let c: string;
let d: string;
let e: string | undefined = undefined;
let f = null;
let g: string;
let h: { id: string };
let row: { owner: { id: string } } | undefined;

g = 'x';
(() => {
  c = 'x';
})();

beforeAll(async () => {
  a = await seed();
  b = await seed();
  d = await seed();
  e = await seed();
  f = await seed();
  g = await seed();
  h = await seed();
});

it.each([1])('creates', async () => {
  row = await seed();
});

afterAll(async () => {
  assert.ok(a);
  await db.a.deleteMany({ where: { id: a } });
  await db.a.delete({ where: { id: b } });
  await db.a.deleteMany({ where: { id: b } });
});

after(async () => {
  await db.a.deleteMany({ where: { id: c, tenant: 't', other: d } });
  await db.a.deleteMany({ where: { id: e } });
  await db.a.deleteMany({ where: { id: f, owner: g } });
  await db.a.deleteMany({ where: { id: h.owner?.id } });
  await db.a.deleteMany({ where: { id: row?.owner.id } });
});

afterAll(async () => {
  if (!d) {
    if (a) return;
  }
  await db.a.deleteMany({ where: { id: d } });
});
