import Redis, { Cluster } from 'ioredis';
import { createClient, createCluster } from 'redis';
export async function run(id: number, key: string) { declare const redis: Cluster; await redis.get(key); }