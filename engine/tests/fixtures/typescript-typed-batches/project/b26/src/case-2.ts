import { Repository } from 'typeorm';
import { User, Code, Member, Category, Note } from './entities';
declare const repo: Repository<User>;
declare const codes: Repository<Code>;
declare const members: Repository<Member>;
declare const categories: Repository<Category>;
declare const notes: Repository<Note>;
declare const ids: number[];
declare const slugs: string[];
declare const rows: { id: number; teamId: number; slug: string; owner: { id: number } }[];
declare const workspaceId: string;
declare const out: unknown[];
declare function stamp(): string;
declare function use(value: unknown): void;
export async function run() {
  for (let index = 0; index < ids.length; index += 500) {
    const part = ids.slice(index, index + 500);
    await repo.delete({ id: In(part) });
  }
}
