import { afterAll, beforeAll, test } from '@playwright/test';
import { prisma } from './db';

let slug: string;

beforeAll(async () => {
  ({ slug } = await seed());
});

test.afterAll(async () => {
  if (prisma) {
    await prisma.store.deleteMany({ where: { slug: { startsWith: slug } } });
  }
});
