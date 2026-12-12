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
import { Versioned } from './entities';
declare const versioned: Repository<Versioned>;
export async function run() {
  for (const id of ids) {
    await versioned.update(id, { id: 1 });
  }
}
