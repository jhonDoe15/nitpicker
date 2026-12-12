import { EntityManager, Repository } from 'typeorm';
import { Customer, Item, Order } from './entities';
declare const orders: Repository<Order>;
declare const items: Repository<Item>;
declare const manager: EntityManager;
export async function run() {
const query = orders.createQueryBuilder('o');
const copy = query.clone().leftJoinAndSelect('o.items', 'i');
query.leftJoinAndSelect('o.payments', 'p');
return [copy, query];
}
