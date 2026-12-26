import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { configurationFiles } from './language-files.mts';

const RUNNER_PATH = path.resolve(import.meta.dirname, 'language-files.mts');

describe('configurationFiles', () => {
  it('rejects a language that is not a folder of the languages root', () => {
    expect(() => configurationFiles({ language: '../core', runnerPath: RUNNER_PATH })).toThrow(
      '../core is not a language folder',
    );
  });

  it('lists the runner import closure with the language resources and no tests', () => {
    const files = configurationFiles({ language: 'rust', runnerPath: RUNNER_PATH });

    expect(files.filter((file) => file.endsWith('/language-files.mts'))).toEqual([
      'core/tooling/runner-language/analyzers/language-files.mts',
    ]);
    expect(files.filter((file) => file.endsWith('.test.mts'))).toEqual([]);
    expect(files).toEqual(files.toSorted());
  });

  it.each(['.mypy_cache-', 'release-1.0-'])(
    'reads no folder as a file under a %s folder of the language',
    (prefix) => {
      const language = path.resolve(import.meta.dirname, '../../../../languages/rust');
      const before = configurationFiles({ language: 'rust', runnerPath: RUNNER_PATH });
      const folder = mkdtempSync(path.join(language, prefix));
      try {
        mkdirSync(path.join(folder, '3.12'));
        writeFileSync(path.join(folder, '3.12', 'cache.json'), '{}');
        const found = configurationFiles({ language: 'rust', runnerPath: RUNNER_PATH })
          .filter((file) => !before.includes(file))
          .map((file) => path.basename(file));

        expect(found).toEqual(prefix.startsWith('.') ? [] : ['cache.json']);
      } finally {
        rmSync(folder, { recursive: true, force: true });
      }
    },
  );
});
