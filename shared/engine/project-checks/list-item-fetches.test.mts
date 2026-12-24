import { writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import type { EngineHooks } from '../engine-run.mts';
import { listItemFetchFindings } from './list-item-fetches.mts';

const REQUEST = {
  projectRoot: '/project',
  files: ['src/list.tsx', 'src/api.ts'],
  environment: { NITPICKER_ENGINE: process.execPath },
  analyzerName: 'structure',
  exceptions: undefined,
};

function answering(output: unknown): EngineHooks {
  return {
    run: (argumentList) => {
      const out = argumentList[argumentList.indexOf('--out') + 1] ?? '';
      writeFileSync(out, JSON.stringify(output));
      return { status: 0, stdout: '', stderr: '' };
    },
  };
}

const ROW = { rule: 'list-item-fetch', file: 'src/list.tsx', line: 6, message: 'rows fetch' };

describe('listItemFetchFindings', () => {
  it('reports each row the engine names', () => {
    const found = listItemFetchFindings(REQUEST, answering({ findings: [ROW] }));
    expect(found).toEqual([
      {
        tool: 'structure',
        rule: 'list-item-fetch',
        classification: 'descriptive',
        identity: 'list-item-fetch:4a71f62e12c08129e9e30b9c',
        path: 'src/list.tsx',
        location: { line: 6 },
        message:
          'rows fetch If this is intended, add {"rule":"list-item-fetch","paths":["src/list.tsx"],' +
          '"reason":"..."} to "exceptions" in nitpicker.config.json.',
      },
    ]);
  });

  it('keeps an excepted file quiet', () => {
    const exceptions = [{ paths: ['src/list.tsx'], rule: 'list-item-fetch', reason: 'one row' }];
    const found = listItemFetchFindings({ ...REQUEST, exceptions }, answering({ findings: [ROW] }));
    expect(found).toEqual([]);
  });

  it('does not start the engine without a file that renders', () => {
    const fail = (): never => {
      throw new Error('started');
    };
    expect(listItemFetchFindings({ ...REQUEST, files: ['src/api.ts'] }, { run: fail })).toEqual([]);
  });

  it('reports nothing when the engine fails or is missing', () => {
    const failed = { run: () => ({ status: 1, stdout: '', stderr: 'boom' }) };
    expect(listItemFetchFindings(REQUEST, failed)).toEqual([]);
    const missing = { ...REQUEST, environment: { NITPICKER_ENGINE: '/no/engine' } };
    expect(listItemFetchFindings(missing, answering({ findings: [ROW] }))).toEqual([]);
  });

  it('keeps the findings of the files read when others could not be', () => {
    const output = { findings: [ROW], handBacks: [{ file: 'src/other.tsx' }] };
    expect(listItemFetchFindings(REQUEST, answering(output))).toHaveLength(1);
  });
});
