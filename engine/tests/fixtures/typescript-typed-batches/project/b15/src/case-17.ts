import { Repository } from 'typeorm';
import { User, Code, Note } from './entities';
declare const repo: Repository<User>;
declare const codes: Repository<Code>;
declare const notes: Repository<Note>;
declare const ids: number[];
declare const rows: { name: string; slug: string; teamId: number; owner: { id: number } }[];
declare const noteRows: { email: string; ownerId: number }[];
declare const entities: { name: string }[];
declare const workspaceId: string;
declare const out: unknown[];
declare function toEntity(row: { name: string }): User;
declare function stamp(): string;
declare function use(value: unknown): void;
export async function run() {
  for (const row of rows) {
    await notes.insert({ email: row.slug, ownerId: 1 });
    await notes.insert({ email: row.name, ownerId: 2 });
  }
}
