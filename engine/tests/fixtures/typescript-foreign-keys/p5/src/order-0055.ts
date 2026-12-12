import { index, integer, pgTable, primaryKey, foreignKey, uniqueIndex, unique, pgSchema, pgTableCreator } from 'drizzle-orm/pg-core';
import * as pg from 'drizzle-orm/pg-core';
import { mysqlTable } from 'drizzle-orm/mysql-core';
export const lines = pgTable('lines', { orderId: integer('order_id'), shopId: integer('shop_id') }, (t) => [foreignKey({ columns: [t.orderId, t.shopId], foreignColumns: [orders.id, orders.shopId] }), index().on(t.shopId)]);