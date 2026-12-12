import { lstatSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
export function f(dir: string) { const names = readdirSync(dir, "utf8", 1);
      for (const name of names) {
      if (statSync(join(dir, name)).isFile()) use(name); }
      }
declare function use(n: string): void;