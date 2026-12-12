import { Repository } from 'typeorm';
import { BigThing, Token, Member, Note, Price, Coupon, Plain, User } from './entities';
declare const ids: number[];
declare const keys: string[];
declare const out: unknown[];
declare const repo: Repository<User>;
export async function run() {
  for (const key of keys) {
    const row = await repo.findOneBy({ nickname: key });
    console.log(row);
  }
}
