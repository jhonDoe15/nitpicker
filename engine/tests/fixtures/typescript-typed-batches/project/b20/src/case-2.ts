import { Repository, In } from 'typeorm';
import { User, Code } from './entities';
declare const repo: Repository<User>;
declare const codes: Repository<Code>;
declare const ids: number[];
declare const emails: string[];
declare const slugs: string[];
declare const events: { workspaceId: string; teamId: number; owner: { id: number } }[];
declare const workspaceId: string;
declare const skip: Set<number>;
declare const out: unknown[];
declare function use(value: unknown): void;
export async function run() {
  const usersById = new Map<number, User>();
  for (let index = 0; index < ids.length; index += 500) {
    const part = ids.slice(index, index + 500);
    for (const row of await repo.findBy({ id: In(part) })) {
      usersById.set(row.id, row);
    }
  }
  const rows = await Promise.all(
    ids.map(async (id) => {
      const user = usersById.get(id) ?? null;
      return user ?? { id };
    }),
  );
  use(rows);
}
