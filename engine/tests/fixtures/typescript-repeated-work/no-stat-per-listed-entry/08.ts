import { lstatSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
export function f(dir: string, k: "isFile") { for (const name of readdirSync(dir)) {
      if (statSync(join(dir, name))[k]()) use(name); } }
declare function use(n: string): void;