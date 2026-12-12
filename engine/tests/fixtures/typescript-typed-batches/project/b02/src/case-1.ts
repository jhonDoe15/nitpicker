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
  const valueByKey = new Map<string, string | null>();
  for (let index = 0; index < ids.length; index += 500) {
    const part = ids.slice(index, index + 500);
    const values = await redis.mget(part);
    for (const [offset, key] of part.entries()) {
      valueByKey.set(key, values[offset] ?? null);
    }
  }
}
