import { lstatSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
export function f(fns: Record<string, (d: string) => void>, d: string) {
      fns[d](d); }