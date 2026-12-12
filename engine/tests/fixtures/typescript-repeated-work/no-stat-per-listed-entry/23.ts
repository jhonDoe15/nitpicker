import { lstatSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
export function files(dir: string) { const names = readdirSync(dir);
      return names.filter((name) => lstatSync(join(dir, name)).isFile()); }