import { lstatSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
export function walk(dir: string) { for (const entry of readdirSync(dir, {
      withFileTypes: true })) {
      if (entry.isDirectory()) walk(join(dir, entry.name)); } }