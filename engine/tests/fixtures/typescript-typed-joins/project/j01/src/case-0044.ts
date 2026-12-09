import { EntityManager, Repository } from 'typeorm';
import { Customer, Item, Order } from './entities';
declare const orders: Repository<Order>;
declare const items: Repository<Item>;
declare const manager: EntityManager;
export async function run() {
return manager.find(Order, { where: {}, relations: { items: true, payments: true }, relationLoadStrategy: 'join' });
}
