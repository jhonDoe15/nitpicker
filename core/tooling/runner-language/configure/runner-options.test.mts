import { describe, expect, it } from 'vitest';
import { runnerArguments } from './runner-options.mts';

describe('runnerArguments', () => {
  it('gives no arguments for empty options', () => {
    expect(runnerArguments({}, {})).toEqual([]);
  });

  it('turns every option into its flag in a fixed order', () => {
    const args = runnerArguments(
      {
        thresholds: { crapLimit: 9, fileLines: 300, unitTestSeconds: 5, ignored: 1 },
        exclude: ['dist/**', 'out/**'],
        exceptions: [
          { rule: 'file-lines', paths: ['a.ts'] },
          { rule: 'crap', paths: ['b.ts'], function: 'run' },
        ],
        mutationOff: true,
        buildOff: true,
        duplicates: { skippedFolders: ['gen'] },
        tools: { pmd: { precedence: ['project', 'nitpicker'] }, ruff: { precedence: ['project'] } },
        testConsole: { allow: ['warn'] },
      },
      {
        formatterArguments: () => ['--formatter', 'x'],
        buildArguments: () => ['--build-tool', 'y'],
      },
    );

    expect(args).toEqual([
      '--crap-limit',
      '9',
      '--exclude',
      'dist/**',
      '--exclude',
      'out/**',
      '--file-limits',
      '{"fileLines":300}',
      '--test-seconds',
      '{"unitTestSeconds":5}',
      '--test-console-allow',
      '["warn"]',
      '--exception',
      '{"rule":"file-lines","paths":["a.ts"]}',
      '--exception',
      '{"rule":"crap","paths":["b.ts"],"function":"run"}',
      '--formatter',
      'x',
      '--mutation',
      'off',
      '--build',
      'off',
      '--build-tool',
      'y',
      '--duplicate-skipped-folders',
      '["gen"]',
      '--pmd-precedence',
      'project,nitpicker',
      '--ruff-precedence',
      'project',
    ]);
  });
});
