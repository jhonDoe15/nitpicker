import { EntityManager, Repository } from 'typeorm';
import { Customer, Item, Order } from './entities';
declare const orders: Repository<Order>;
declare const items: Repository<Item>;
declare const manager: EntityManager;
export async function run() {
const relations = ['items', 'customer.addresses'];
return orders.findAndCount({ where: {}, relations });
}
