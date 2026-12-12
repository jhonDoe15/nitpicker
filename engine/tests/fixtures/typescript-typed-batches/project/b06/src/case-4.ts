import Redis, { Cluster } from 'ioredis';
import { createClient, createCluster } from 'redis';
export async function run(id: number, key: string) { declare const client: ReturnType<typeof createCluster>; await client.get(key); }