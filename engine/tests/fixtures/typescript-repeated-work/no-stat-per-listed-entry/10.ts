import { lstatSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
export function f(dir: string) { if (statSync(dir).isDirectory()) use(dir);
      }
declare function use(n: string): void;