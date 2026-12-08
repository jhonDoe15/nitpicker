import { lstatSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
export function sizes(dir: string) {
      return readdirSync(dir).map((name) => statSync(join(dir, name)).size); }