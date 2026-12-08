import { readdir, stat } from 'node:fs/promises';
import { join } from 'node:path';
export async function walk(dir: string) {
      for (const name of await readdir(dir)) { const info = await stat(join(dir, name));
      if (info.isDirectory()) await walk(join(dir, name)); } }