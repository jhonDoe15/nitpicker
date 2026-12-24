import { describe, beforeEach, afterEach, it } from '@jest/globals';
import { db } from './db';

describe('orders', () => {
  let storeId: bigint;
  let created: string | undefined;

  beforeEach(async () => {
    storeId = await seed();
  });

  it('creates', async () => {
    created = await db.order.create({ storeId });
  });

  afterEach(async () => {
    const where = { storeId };
    await db.order.deleteMany({ where });
    await db.$transaction([db.line.deleteMany({ where: { orderId: created!, name: { startsWith: 'x' } } })]);
  });
});
