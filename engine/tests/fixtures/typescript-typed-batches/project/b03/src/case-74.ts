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

type Item = { id: string; count: number; tags: string[]; owner: { id: string }; touch(): void };
declare const items: Item[];
declare function normalize(value: unknown): void;
export async function run() { for (const t of items) { const first = t.tags.slice(0, 1); use(first); const u = await load(t.id); out.push(u); } }