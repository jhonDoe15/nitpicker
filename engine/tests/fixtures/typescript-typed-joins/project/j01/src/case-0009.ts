import { EntityManager, Repository } from 'typeorm';
import { Customer, Item, Order } from './entities';
declare const orders: Repository<Order>;
declare const items: Repository<Item>;
declare const manager: EntityManager;
export async function run() {
return Promise.all([orders.find({ relations: ['items'] }), orders.find({ relations: ['payments'] })]);
}
