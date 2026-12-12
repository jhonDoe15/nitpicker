import Redis, { Cluster } from 'ioredis';
import { createClient, createCluster } from 'redis';
export async function run(id: number, key: string) { await createClient().get(key); }