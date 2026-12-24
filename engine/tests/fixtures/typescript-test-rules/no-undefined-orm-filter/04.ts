import { afterAll, beforeAll, expect } from 'vitest';
import { randomUUID } from 'node:crypto';
import { prisma } from './db';

const fixed = randomUUID();
let seeded = '';
let guarded: string;
let early: string;
let checked: string;
let other: string;
let listed: string;
let single: string;
let object: { id: string };
let unused: string;

beforeAll(async () => {
  seeded = await seed();
  guarded = await seed();
  early = await seed();
  checked = await seed();
  other = await seed();
  listed = await seed();
  single = await seed();
  object = await seed();
});

afterAll(async () => {
  await prisma.a.deleteMany({ where: { id: fixed, name: seeded } });
  if (guarded) {
    await prisma.b.deleteMany({ where: { id: guarded } });
  }
  guarded && (await prisma.b.deleteMany({ where: { id: guarded } }));
  if (!early) return;
  await prisma.c.deleteMany({ where: { id: early } });
  expect(checked).toBeDefined();
  await prisma.d.deleteMany({ where: { id: checked } });
  await prisma.e.deleteMany({ where: { id: { in: [listed, other] } } });
  await prisma.f.delete({ where: { id: single } });
  await prisma.g.deleteMany({ where: { id: object.id, owner: unused } });
  await collection.deleteMany({ id: other });
});

async function cleanup(id?: string) {
  await prisma.h.deleteMany({ where: { id: other } });
}
