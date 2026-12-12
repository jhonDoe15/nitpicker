import { lstatSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
export function f(dir: string) { for (const name of readdirSync(dir)) {
      const info = statSync(join(dir, name)); if (info.isFile()) use(info.mtimeMs); }
        }
declare function use(n: number): void;