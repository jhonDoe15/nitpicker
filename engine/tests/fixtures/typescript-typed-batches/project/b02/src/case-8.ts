import Redis, { Cluster } from 'ioredis';
declare const redis: Redis;
declare const cluster: Cluster;
declare const ids: string[];
declare const nums: number[];
declare const events: { workspaceId: string; owner: { slug: string } }[];
declare const seen: Set<string>;
declare const out: unknown[];
declare function use(value: unknown): void;
export async function run() {
  for (const id of ids) {
    const value = await redis.get(id);
    const parsed = value === null ? null : JSON.parse(value);
    out.push(parsed);
  }
}
