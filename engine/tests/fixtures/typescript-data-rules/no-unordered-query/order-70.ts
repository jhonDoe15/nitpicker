import { count, eq, max, sql } from 'drizzle-orm';
import { db, jobs } from './db.ts';
export const f = () => db.select({}).from(jobs).limit(1);
