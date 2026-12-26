import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { eagerFiles, eagerLanguageFiles } from './test-support/language-closure.mts';

const PACKAGE_ROOT = path.resolve(import.meta.dirname, '../..');

function packageWith(files: Readonly<Record<string, string>>): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-closure-'));
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), text);
  }
  return root;
}

describe('eagerFiles', () => {
  it.each(['core/bin.mts', 'core/command/checks/check-cli.mts'])(
    'keeps the full command line and every language out of %s',
    (start) => {
      const files = eagerFiles(PACKAGE_ROOT, start);

      expect(files).toContain(start);
      expect(files.filter((file) => /^(?:core\/cli\.mts$|languages\/)/u.test(file))).toEqual([]);
    },
  );
});

describe('eagerLanguageFiles', () => {
  it('imports no Java, Python, Go or Rust code outside their catalogs until a project needs it', () => {
    expect(eagerLanguageFiles(PACKAGE_ROOT, 'core/cli.mts')).toEqual([]);
  });

  it('follows static runtime imports, but not type imports, catalogs or import() calls', () => {
    const root = packageWith({
      'core/cli.mts': [
        "import { a } from './a.mts';",
        "import type { T } from '../languages/go/types.mts';",
        "export { c } from '../languages/java/catalog/c.mts';",
        "const lazy = () => import('../languages/python/entry.mts');",
        'export const value = 1;',
      ].join('\n'),
      'core/a.mts': "import { run } from '../languages/java/run.mts';\nimport './a.mts';",
      'languages/java/run.mts': '',
      'languages/java/catalog/c.mts': '',
    });

    expect(eagerLanguageFiles(root, 'core/cli.mts')).toEqual(['languages/java/run.mts']);
  });
});
