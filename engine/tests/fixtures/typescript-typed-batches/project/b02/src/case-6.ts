import Redis, { Cluster } from 'ioredis';
declare const redis: Redis;
declare const cluster: Cluster;
declare const ids: string[];
declare const nums: number[];
declare const events: { workspaceId: string; owner: { slug: string } }[];
declare const seen: Set<string>;
declare const out: unknown[];
declare function use(value: unknown): void;
export class Cache {
  private readonly redis!: Redis;
  async run() {
    for (const id of ids) {
      const value = await this.redis.get(id);
      out.push(value);
    }
  }
}
