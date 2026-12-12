import { lstatSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
export function f(dir: string) { for (const [first] of readdirSync(dir)) {
      if (statSync(join(dir, first)).isFile()) use(first); }
      }
declare function use(n: string): void;