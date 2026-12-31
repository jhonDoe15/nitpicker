import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';

export function writeTree(root: string, files: Readonly<Record<string, string>>): void {
  for (const [file, text] of Object.entries(files)) {
    const target = path.resolve(root, file);
    if (!target.startsWith(root + path.sep)) {
      throw new Error(`${file} is outside ${root}`);
    }
    mkdirSync(path.dirname(target), { recursive: true });
    writeFileSync(target, text);
  }
}
