import { Repository } from 'typeorm';
import { User, Code, BigThing, Token, Member } from './entities';
import { Note, Price, Coupon, Plain } from './entities';
export async function run(id: number, key: string) { class UserRepository extends Repository<User> {}
declare const repo: UserRepository; await repo.findOneBy({ id }); }