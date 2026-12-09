import { Repository, EntityManager } from 'typeorm';
import { Order, Basket } from './store';
declare const orders: Repository<Order>;
declare const baskets: Repository<Basket>;
declare const manager: EntityManager;
declare function use(value: unknown): void;
declare const where: object;
export async function run() { const found = await orders.find({ where: { total: 1 }, take: 5 }); for (const order of found) { use(await order.customer); } }