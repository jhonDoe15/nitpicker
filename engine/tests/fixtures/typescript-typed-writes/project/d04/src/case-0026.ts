import { Queue } from 'bullmq'; import type { Knex } from 'knex';
import type { DataSource, Repository } from 'typeorm'; import { Model, type Sequelize } from 'sequelize';
import { PrismaClient, type Status } from '../generated/source/client';
const store = new PrismaClient(); const audit = new PrismaClient(); const queue = new Queue('orders');
declare const source: DataSource; declare const orderRepository: Repository<object>; declare const status: Status;
declare const sequelize: Sequelize; declare const knex: Knex; class Order extends Model {} const row = new Order();
async function saved() { return store.order.create({ data: {} }); }
type Client = Pick<PrismaClient, "order">; async function savedWith(db: Client) { return db.order.create({ data: {} }); }
export async function run() { const runner = source.createQueryRunner(); await runner.startTransaction(); const order = await runner.manager.save({ id: '1' }); if (order) { await runner.commitTransaction(); } await queue.add('made', { orderId: order.id }); }
