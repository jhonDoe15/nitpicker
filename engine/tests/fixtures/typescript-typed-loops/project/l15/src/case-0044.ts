import { Repository, EntityManager } from 'typeorm';
import { Order, Basket } from './store';
declare const orders: Repository<Order>;
declare const baskets: Repository<Basket>;
declare const manager: EntityManager;
declare function use(value: unknown): void;
declare const where: object;
export async function run() { for (const order of await orders.find()) { const { customer } = (order satisfies Order); await customer; } }
