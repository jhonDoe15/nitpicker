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
});
