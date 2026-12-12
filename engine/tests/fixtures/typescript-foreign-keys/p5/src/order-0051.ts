import { index, integer, pgTable, primaryKey, foreignKey, uniqueIndex, unique, pgSchema, pgTableCreator } from 'drizzle-orm/pg-core';
import * as pg from 'drizzle-orm/pg-core';
import { mysqlTable } from 'drizzle-orm/mysql-core';
const shop = pgSchema('shop');
export const lines = shop.table('lines', { orderId: integer('order_id').references(() => orders.id) });