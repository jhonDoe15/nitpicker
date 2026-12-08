import { lstatSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
export function f(dir: string) { for (const name of readdirSync(dir)) {
      if (statSync(join(dir, name, "package.json")).isFile()) use(name); }
      }
declare function use(n: string): void;