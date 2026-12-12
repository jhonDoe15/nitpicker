import { lstatSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
export function f(dir: string, names: string[]) {
      return names.filter(((name: string) =>
      statSync(join(dir, name)).isFile()) as (name: string) => boolean); }