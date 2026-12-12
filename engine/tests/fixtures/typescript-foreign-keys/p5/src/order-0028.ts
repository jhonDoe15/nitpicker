import { index, integer, pgTable, primaryKey, foreignKey, uniqueIndex, unique, pgSchema, pgTableCreator } from 'drizzle-orm/pg-core';
import * as pg from 'drizzle-orm/pg-core';
import { mysqlTable } from 'drizzle-orm/mysql-core';
export const lines = pgTable('lines', { orderId: integer('order_id') }, (t) => [foreignKey({ columns: [t.orderId], foreignColumns: [orders.id] }), index().on(t.orderId)]);