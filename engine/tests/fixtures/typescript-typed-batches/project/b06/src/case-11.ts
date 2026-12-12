import { Repository } from 'typeorm';
import { User, Code, BigThing, Token, Member } from './entities';
import { Note, Price, Coupon, Plain } from './entities';
export async function run(id: number, key: string) { declare const repo: Repository<User>; await repo.findOneBy({ nickname: key }); }