import { afterAll, beforeAll } from 'vitest';
import { prisma } from './db';

afterAll(async () => {
  let id: string;
  id = await lookup();
  await prisma.a.deleteMany({ where: { id } });
});

let ran: string;
ran = compute();
let loose: string;
beforeAll(() => {
  loose = 'x';
});
loose = 'y';

afterAll(async () => {
  await prisma.a.deleteMany({ where: { id: ran } });
  await prisma.a.deleteMany({ where: { id: loose, other: imported } });
});
