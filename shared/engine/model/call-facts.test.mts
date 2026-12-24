import { readFileSync, writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { callRows } from './call-facts.mts';

const ENGINE = { NITPICKER_ENGINE: process.execPath };
const ROW = { file: 'src/a.ts', line: 1, name: 'save', calls: 1, failure: null };

function after(argumentList: readonly string[], flag: string): string {
  return argumentList[argumentList.indexOf(flag) + 1] ?? '';
}

describe('the rows of the call facts', () => {
  it('sends the tests, entries and packages and keeps the rows', () => {
    const sent: Record<string, string> = {};
    const rows = callRows(
      {
        projectRoot: '/project',
        files: ['src/a.ts', 'src/a.test.ts'],
        tests: ['src/a.test.ts'],
        entries: ['src/a.ts'],
        packages: [{ name: 'app' }],
        environment: ENGINE,
      },
      {
        run: (argumentList) => {
          for (const flag of ['--tests', '--entries', '--packages']) {
            sent[flag] = readFileSync(after(argumentList, flag), 'utf8');
          }
          writeFileSync(after(argumentList, '--out'), JSON.stringify({ unusedResults: [ROW] }));
          return { status: 0, stdout: '', stderr: '' };
        },
      },
    );

    expect(rows).toEqual({ unused: [ROW], needless: [], steps: [], unread: [] });
    expect(sent).toEqual({
      '--tests': 'src/a.test.ts',
      '--entries': 'src/a.ts',
      '--packages': '[{"name":"app"}]',
    });
  });

  it('does not start the engine without files', () => {
    const run = () => {
      throw new Error('the engine must not start');
    };
    const request = { projectRoot: '/project', files: [], tests: [], entries: [], packages: [] };

    expect(callRows({ ...request, environment: ENGINE }, { run })).toEqual({
      unused: [],
      needless: [],
      steps: [],
      unread: [],
    });
  });
});
