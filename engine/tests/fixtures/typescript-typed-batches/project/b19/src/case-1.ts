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
  for (let index = 0; index < rows.length; index += 100) {
    const part = rows.slice(index, index + 100);
    await notes.insert(part.map((row) => ({ email: row.slug, ownerId: 1 })));
  }
}
