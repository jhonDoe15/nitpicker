import { lstatSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
export function f(dir: string, api: Record<string, (d: string) => string[]>,
      kind: string) {
      const names = api[kind](dir); for (const name of names) {
      if (statSync(join(dir, name)).isFile()) use(name); }
      }
declare function use(n: string): void;