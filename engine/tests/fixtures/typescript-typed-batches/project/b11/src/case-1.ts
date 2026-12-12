import { Repository } from 'typeorm';
import { BigThing, Token, Member, Note, Price, Coupon, Plain, User } from './entities';
declare const ids: number[];
declare const keys: string[];
declare const out: unknown[];
class Wrapper {
  findOneBy(where: { id: number }) {
    return where;
  }
}
declare const repo: Wrapper;
void [repo, ids];
