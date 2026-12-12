import { lstatSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
export function f(dir: string, names: string[]) { for (const name of names) {
      if (statSync(join(dir, name)).isDirectory()) use(name); }
      }
declare function use(n: string): void;