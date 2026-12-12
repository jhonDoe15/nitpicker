import { createClient, createCluster } from 'redis';
declare const client: ReturnType<typeof createClient>;
declare const cluster: ReturnType<typeof createCluster>;
declare const ids: string[];
declare const out: unknown[];
export async function run() {
  for (const id of ids) {
    const value = await client.get(`session:${id}`);
    if (value === null) {
      continue;
    }
    out.push(value);
  }
}
