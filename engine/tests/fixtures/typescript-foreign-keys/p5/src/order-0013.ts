import { index, integer, pgTable, primaryKey, foreignKey, uniqueIndex, unique, pgSchema, pgTableCreator } from 'drizzle-orm/pg-core';
import * as pg from 'drizzle-orm/pg-core';
import { mysqlTable } from 'drizzle-orm/mysql-core';
export const lines = pgTable('lines', { orderId: integer('order_id').references(() => orders.id) }, (table) => [index('lines_order').on(table.orderId, table.id)]);