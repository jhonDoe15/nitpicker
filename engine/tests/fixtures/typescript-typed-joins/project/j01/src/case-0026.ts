import { EntityManager, Repository } from 'typeorm';
import { Customer, Item, Order } from './entities';
declare const orders: Repository<Order>;
declare const items: Repository<Item>;
declare const manager: EntityManager;
export async function run() {
return manager.createQueryBuilder(Item, 'i').leftJoinAndSelect('i.options', 'op').leftJoinAndSelect('op.tags', 't').leftJoinAndSelect('op.notes', 'n').getMany();
}
