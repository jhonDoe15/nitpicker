import { existsSync, readdirSync } from 'node:fs';
import path from 'node:path';

export function siblingNames(filename: string): string[] {
  const directory = path.dirname(filename);
  return existsSync(directory) ? readdirSync(directory) : [];
}
