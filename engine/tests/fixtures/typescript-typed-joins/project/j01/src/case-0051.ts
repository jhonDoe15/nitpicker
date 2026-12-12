import { EntityManager, Repository } from 'typeorm';
import { Customer, Item, Order } from './entities';
declare const orders: Repository<Order>;
declare const items: Repository<Item>;
declare const manager: EntityManager;
export async function run() {
return orders.createQueryBuilder('o').leftJoinAndSelect('o.items.options', 'x').leftJoinAndSelect('o.payments', 'p').leftJoinAndSelect('o.items', 'i').getMany();
}
