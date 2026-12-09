import { EntityManager, Repository } from 'typeorm';
import { Customer, Item, Order } from './entities';
declare const orders: Repository<Order>;
declare const items: Repository<Item>;
declare const manager: EntityManager;
export async function run() {
return orders.createQueryBuilder('o').leftJoinAndSelect('o.customer', 'c').leftJoinAndSelect('c.addresses', 'a').leftJoinAndSelect('o.items', 'i').getMany();
}
