import { EntityManager, Repository } from 'typeorm';
import { Customer, Item, Order } from './entities';
declare const orders: Repository<Order>;
declare const items: Repository<Item>;
declare const manager: EntityManager;
export async function run() {
return orders.createQueryBuilder(undefined, 'o').leftJoinAndSelect('o.items', 'i').leftJoinAndSelect('o.payments', 'p').getMany();
}
