import { index, integer, pgTable, primaryKey, foreignKey, uniqueIndex, unique, pgSchema, pgTableCreator } from 'drizzle-orm/pg-core';
import * as pg from 'drizzle-orm/pg-core';
import { mysqlTable } from 'drizzle-orm/mysql-core';
export const lines = pgTable('lines', { orderId: integer('order_id').references(() => orders.id), position: integer('position') }, (t) => [primaryKey({ columns: [t.orderId, t.position] })]);