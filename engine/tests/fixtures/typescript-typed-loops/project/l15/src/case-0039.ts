import { Repository, EntityManager } from 'typeorm';
import { Order, Basket } from './store';
declare const orders: Repository<Order>;
declare const baskets: Repository<Basket>;
declare const manager: EntityManager;
declare function use(value: unknown): void;
declare const where: object;
export async function run() { let rows = await orders.find(); rows = []; for (const order of rows) { await order.customer; } }
