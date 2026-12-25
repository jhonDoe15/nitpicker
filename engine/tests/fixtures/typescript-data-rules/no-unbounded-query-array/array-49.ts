import { inArray } from 'drizzle-orm';
import { db, orders } from './db.ts';
import { LIVE_STATES } from './states.ts';
import DataLoader from 'dataloader';
import { settings } from './settings.ts';
async function load(ids: readonly string[]) { return db.select().from(orders).where(inArray(orders.id, ids)); }
export const users = new DataLoader(load, { maxBatchSize: 100 });
export const users = new DataLoader(load);
