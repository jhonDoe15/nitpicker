import { Repository } from 'typeorm';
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
  await Promise.all(
    events.map(async (event) => {
      if (event.teamId < 0) {
        return null;
      }
      const user = await repo.findOneBy({ id: event.teamId });
      return user;
    }),
  );
}
