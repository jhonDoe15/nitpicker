import { describe, expect, it } from 'vitest';
import { withEngineNoticesSync } from '../../engine/notices/notice-scope.mts';
import { scriptCheckFindings } from './script-checks.mts';
import { answering, requestFor, rulesAsked } from './test-support/engine-answer.mts';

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
    'failed-read-as-empty',
    'rescanned-stream-text',
    'work-outlives-timeout',
    'unchanged-search-in-loop',
    'overwritten-optional-spread',
    'overwritten-merge',
    'skipped-request-validation',
    'no-imported-state-change',
    'unrounded-cents',
    'ignored-falsy-value',
    'payment-amount-from-request',
    'request-without-route',
    'skipped-month',
  ])('reports %s', (rule) => {
    const found = scriptCheckFindings(REQUEST, answering({ findings: [{ ...ROW, rule }] }));
    expect(found.map((finding) => finding.rule)).toEqual([rule]);
  });

  it('knows an undefined variable again by its name, whatever client module leads there', () => {
    const rowOf = (subject: string, client: string) => ({
      rule: 'undefined-client-env',
      file: 'src/api.ts',
      line: 3,
      message: `undefined in the browser through ${client}`,
      data: { subject },
    });
    const rows = [rowOf('API_URL', 'a.tsx'), rowOf('API_URL', 'b.tsx'), rowOf('KEY', 'a.tsx')];
    const [first, renamed, other] = rows.map(
      (row) => scriptCheckFindings(REQUEST, answering({ findings: [row] }))[0]?.identity,
    );
    expect(renamed).toBe(first);
    expect(other).not.toBe(first);
  });

  it('knows a skipped request rule by its place, whatever the message says', () => {
    const row = { ...ROW, rule: 'skipped-request-validation', file: 'src/order.ts' };
    const rows = [
      { ...row, message: 'nothing goes into it', data: { subject: 'Order.lines' } },
      { ...row, message: 'its class is not built', data: { subject: 'Order.lines' } },
      { ...row, message: 'its class is not built', data: { subject: 'Order.first' } },
    ];
    const found = scriptCheckFindings(REQUEST, answering({ findings: rows }));
    const identities = found.map((finding) => finding.identity);
    expect(identities[1]).toBe(identities[0]);
    expect(identities[2]).not.toBe(identities[0]);
  });

  it('tells the engine what the project accepts for a rule, and only for that rule', () => {
    const started: string[][] = [];
    const run = (command: readonly string[]) => {
      started.push(command.filter((word) => word === command[0] || /^--accept$|^log/u.test(word)));
      return { status: 1, stdout: '', stderr: '' };
    };
    const rules = { 'failed-read-as-empty': { accept: ['log', 'report'] } };
    scriptCheckFindings({ ...REQUEST, files: ['src/env.js'], rules }, { run });
    expect(started.slice(0, 3)).toEqual([
      ['script-checks'],
      ['undefined-client-env'],
      ['failed-read-as-empty', '--accept', 'log,report'],
    ]);
  });

  it('keeps an excepted file quiet', () => {
    const exceptions = [{ paths: ['src/list.tsx'], rule: 'list-item-fetch', reason: 'one row' }];
    const found = scriptCheckFindings({ ...REQUEST, exceptions }, answering({ findings: [ROW] }));
    expect(found).toEqual([]);
  });

  it.each([
    [
      ['src/env.js'],
      [
        'undefined-client-env',
        'failed-read-as-empty',
        'rescanned-stream-text',
        'work-outlives-timeout',
        'unchanged-search-in-loop',
        'overwritten-optional-spread',
        'overwritten-merge',
        'no-imported-state-change',
        'skipped-request-validation',
        'unrounded-cents',
        'ignored-falsy-value',
        'payment-amount-from-request',
        'request-without-route',
        'skipped-month',
      ],
    ],
    [
      ['src/api.ts', 'src/api.mts'],
      [
        'undefined-client-env',
        'lossy-json-type',
        'failed-read-as-empty',
        'rescanned-stream-text',
        'work-outlives-timeout',
        'unchanged-search-in-loop',
        'overwritten-optional-spread',
        'overwritten-merge',
        'no-imported-state-change',
        'skipped-request-validation',
        'unrounded-cents',
        'ignored-falsy-value',
        'payment-amount-from-request',
        'request-without-route',
        'skipped-month',
      ],
    ],
    [
      ['src/list.jsx'],
      [
        'list-item-fetch',
        'undefined-client-env',
        'stale-prop-copy',
        'failed-read-as-empty',
        'rescanned-stream-text',
        'work-outlives-timeout',
        'unchanged-search-in-loop',
        'overwritten-optional-spread',
        'overwritten-merge',
        'no-imported-state-change',
        'skipped-request-validation',
        'unrounded-cents',
        'ignored-falsy-value',
        'payment-amount-from-request',
        'request-without-route',
        'skipped-month',
      ],
    ],
  ])('starts the engine for %j only with the checks that read them', (files, commands) => {
    const started: string[] = [];
    const run = (command: readonly string[]) => {
      started.push(...(command[0] === 'script-checks' ? rulesAsked(command) : command.slice(0, 1)));
      return { status: 1, stdout: '', stderr: '' };
    };
    scriptCheckFindings({ ...REQUEST, files }, { run });
    expect(started.toSorted()).toEqual(commands.toSorted());
  });

  it('reports nothing when the engine fails or is missing', () => {
    const failed = { run: () => ({ status: 1, stdout: '', stderr: 'boom' }) };
    expect(scriptCheckFindings(REQUEST, failed)).toEqual([]);
    const missing = { ...REQUEST, environment: { NITPICKER_ENGINE: '/no/engine' } };
    expect(scriptCheckFindings(missing, answering({ findings: [ROW] }))).toEqual([]);
  });

  it('starts one engine for the checks that read one file at a time', () => {
    const started: string[] = [];
    const run = ([command = '']: readonly string[]) => {
      started.push(command);
      return { status: 1, stdout: '', stderr: '' };
    };
    scriptCheckFindings(REQUEST, { run });
    expect(started).toEqual([
      'script-checks',
      'undefined-client-env',
      'failed-read-as-empty',
      'work-outlives-timeout',
      'skipped-request-validation',
      'payment-amount-from-request',
      'request-without-route',
      'skipped-month',
    ]);
  });

  it('names each check of the shared run when the engine fails', () => {
    const failed = { run: () => ({ status: 1, stdout: '', stderr: 'boom' }) };
    const { failures } = withEngineNoticesSync(() => scriptCheckFindings(REQUEST, failed));
    expect(failures).toHaveLength(17);
  });

  it('keeps the findings of the files read when others could not be', () => {
    const output = { findings: [ROW], handBacks: [{ file: 'src/other.tsx' }] };
    expect(scriptCheckFindings(REQUEST, answering(output))).toHaveLength(1);
  });
});
