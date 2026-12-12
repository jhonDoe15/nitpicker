import { Repository } from 'typeorm';
import { User } from './entities';
declare const repo: Repository<User>;
declare const ids: string[];
declare const pairs: [string, number][];
declare const set: Set<string>;
declare const holder: { ids: string[] };
declare const scope: string;
declare const out: unknown[];
type Row = { name: string; tags: string[]; meta: { n: number } } | null;
declare function load(id: string, extra?: unknown): Promise<Row>;
declare function use(value: unknown): void;
declare function pause(): Promise<void>;
declare function key(): string;
export async function run() { await Promise.all(ids.map(async (id, index) => { const u = await load(id); return [u, index]; })); }