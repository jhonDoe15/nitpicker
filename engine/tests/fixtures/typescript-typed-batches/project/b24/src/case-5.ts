import { Repository, In } from 'typeorm';
import { User } from './entities';
declare const repo: Repository<User>;
declare const ids: number[];
declare const out: unknown[];
export async function run() {
  const usersById = 1;
  console.log(usersById);
  for (const id of ids) {
    const user = await repo.findOneBy({ id });
    console.log(user);
  }
}
