import { Repository, In } from 'typeorm';
import { User } from './entities';
declare const repo: Repository<User>;
declare const ids: number[];
declare const out: unknown[];
declare function use(value: unknown): void;
export async function run() {
  for (const id of ids) {
    const user = await repo.findOneBy({ id });
    console.log(user);
  }
  use(In([1]));
}
