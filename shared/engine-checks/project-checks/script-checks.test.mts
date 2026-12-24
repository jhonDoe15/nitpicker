import { describe, expect, it } from 'vitest';
import { scriptCheckFindings } from './script-checks.mts';
import { answering, requestFor } from './test-support/engine-answer.mts';

const REQUEST = requestFor(['src/list.tsx', 'src/api.ts', 'src/env.js']);
const ROW = { rule: 'list-item-fetch', file: 'src/list.tsx', line: 6, message: 'rows fetch' };

describe('scriptCheckFindings', () => {
  it('reports each row the engine names', () => {
    const found = scriptCheckFindings(REQUEST, answering({ findings: [ROW] }));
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

  it.each([
    'list-item-fetch',
    'undefined-client-env',
    'stale-prop-copy',
    'lossy-json-type',
    'skipped-request-validation',
  ])('reports %s', (rule) => {
    const found = scriptCheckFindings(REQUEST, answering({ findings: [{ ...ROW, rule }] }));
    expect(found.map((finding) => finding.rule)).toEqual([rule]);
  });

  it('knows a kept prop again by its component, whatever the names around it', () => {
    const rowOf = (subject: string, setter: string) => ({
      rule: 'stale-prop-copy',
      file: 'src/list.tsx',
      line: 8,
      message: `keeps the first value when ${setter} picks another one`,
      data: { subject },
    });
    const rows = [
      rowOf('Form.user', 'setPicked'),
      rowOf('Form.user', 'setChosen'),
      rowOf('Card.user', 'setPicked'),
    ];
    const [first, renamed, other] = rows.map(
      (row) => scriptCheckFindings(REQUEST, answering({ findings: [row] }))[0]?.identity,
    );
    expect(renamed).toBe(first);
    expect(other).not.toBe(first);
  });

  it('keeps an excepted file quiet', () => {
    const exceptions = [{ paths: ['src/list.tsx'], rule: 'list-item-fetch', reason: 'one row' }];
    const found = scriptCheckFindings({ ...REQUEST, exceptions }, answering({ findings: [ROW] }));
    expect(found).toEqual([]);
  });

  it.each([
    [['src/env.js'], ['undefined-client-env', 'skipped-request-validation']],
    [
      ['src/api.ts', 'src/api.mts'],
      ['undefined-client-env', 'lossy-json-type', 'skipped-request-validation'],
    ],
    [
      ['src/list.jsx'],
      ['list-item-fetch', 'undefined-client-env', 'stale-prop-copy', 'skipped-request-validation'],
    ],
  ])('starts the engine for %j only with the checks that read them', (files, commands) => {
    const started: string[] = [];
    const run = ([command = '']: readonly string[]) => {
      started.push(command);
      return { status: 1, stdout: '', stderr: '' };
    };
    scriptCheckFindings({ ...REQUEST, files }, { run });
    expect(started).toEqual(commands);
  });

  it('reports nothing when the engine fails or is missing', () => {
    const failed = { run: () => ({ status: 1, stdout: '', stderr: 'boom' }) };
    expect(scriptCheckFindings(REQUEST, failed)).toEqual([]);
    const missing = { ...REQUEST, environment: { NITPICKER_ENGINE: '/no/engine' } };
    expect(scriptCheckFindings(missing, answering({ findings: [ROW] }))).toEqual([]);
  });

  it('keeps the findings of the files read when others could not be', () => {
    const output = { findings: [ROW], handBacks: [{ file: 'src/other.tsx' }] };
    expect(scriptCheckFindings(REQUEST, answering(output))).toHaveLength(1);
  });
});
