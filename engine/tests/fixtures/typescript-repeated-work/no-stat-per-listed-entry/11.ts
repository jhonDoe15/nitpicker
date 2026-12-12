import { lstatSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
export function f(dir: string) { const names = ["a", "b"]; for (const name of names) {
      if (statSync(join(dir, name)).isFile()) use(name); }
      }
declare function use(n: string): void;