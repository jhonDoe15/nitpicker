import { createClient, createCluster } from 'redis';
declare const client: ReturnType<typeof createClient>;
declare const cluster: ReturnType<typeof createCluster>;
declare const ids: string[];
declare const out: unknown[];
export async function run() {
  for (const id of ids) {
    const value = await cluster.get(id);
    out.push(value);
  }
}
