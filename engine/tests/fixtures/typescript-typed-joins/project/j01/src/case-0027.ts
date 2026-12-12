import { EntityManager, Repository } from 'typeorm';
import { Customer, Item, Order } from './entities';
declare const orders: Repository<Order>;
declare const items: Repository<Item>;
declare const manager: EntityManager;
export async function run() {
return manager.createQueryBuilder().select('o').from(Order, 'o').leftJoinAndSelect('o.items', 'i').leftJoinAndSelect('o.payments', 'p').getMany();
}
