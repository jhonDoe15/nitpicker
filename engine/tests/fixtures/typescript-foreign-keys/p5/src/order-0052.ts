import { index, integer, pgTable, primaryKey, foreignKey, uniqueIndex, unique, pgSchema, pgTableCreator } from 'drizzle-orm/pg-core';
import * as pg from 'drizzle-orm/pg-core';
import { mysqlTable } from 'drizzle-orm/mysql-core';
const table = pgTableCreator((name) => `shop_${name}`);
export const lines = table('lines', { orderId: integer('order_id').references(() => orders.id) });