import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import type { ProjectFiles } from './reuse-project.mts';

const FIXTURES = path.join(import.meta.dirname, '../../fixtures/reuse-families');

export function familyFixture(name: 'parallel' | 'parallel-clean' | 'key-tables'): ProjectFiles {
  const root = path.resolve(FIXTURES, name);
  if (!root.startsWith(`${FIXTURES}${path.sep}`)) {
    throw new Error(`${name} is not a fixture folder`);
  }
  const files = readdirSync(root, { recursive: true, withFileTypes: true }).filter((entry) =>
    entry.isFile(),
  );
  return Object.fromEntries(
    files.map((entry) => {
      const file = path.join(entry.parentPath, entry.name);
      return [path.relative(root, file).split(path.sep).join('/'), readFileSync(file, 'utf8')];
    }),
  );
}
