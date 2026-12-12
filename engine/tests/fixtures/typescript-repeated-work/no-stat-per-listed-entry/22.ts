import { lstatSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
export function walk(dir: string) {
      for (const name of readdirSync(dir)) {
      if (statSync(join(dir, name)).isDirectory()) walk(join(dir, name)); } }