import { lstatSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
export function f(dir: string, other: string) { for (const name of readdirSync(dir)) {
      if (statSync(`${name}/${other}`).isFile()) use(name); }
      }
declare function use(n: string): void;