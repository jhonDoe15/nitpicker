import { Repository, EntityManager } from 'typeorm';
import { Order, Basket } from './store';
declare const orders: Repository<Order>;
declare const baskets: Repository<Basket>;
declare const manager: EntityManager;
declare function use(value: unknown): void;
declare const where: object;
export async function run() { let order: Order; const first = (await orders.find())[0]!; for (order of [first]) { await order.customer; } }
