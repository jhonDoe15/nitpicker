import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseAnalyzerReport } from '../../../core/diff/comparison/finding-schema.mts';
import { GREW_MESSAGES, HELD_MESSAGES, MESSAGES, renderMessage } from '../../../shared/policy.mts';
import { hash } from '../../../shared/rules/finding-parts.mts';
import { ingestPythonCrap } from './crap.mts';
import { parseFunctionEntries } from './typed/coverage-types.mts';
import type { CrapOptions, PythonFunctionEntry } from './typed/coverage-types.mts';

const fixture = (name: string): string =>
  readFileSync(path.resolve(import.meta.dirname, 'fixtures', name), 'utf8');
const functionEntries = () => parseFunctionEntries(fixture('crap-functions.json'));
const entry = (
  file: string,
  name: string,
  [definition, end]: [number, number],
  complexity = 1,
): PythonFunctionEntry => ({
  file,
  name,
  start: definition,
  definition,
  bodyStart: definition + 1,
  end,
  complexity,
});
const ingest = (options: CrapOptions = {}, functions = functionEntries()) =>
  ingestPythonCrap(functions, fixture('crap-coverage.json'), options).findings;

const scores = (options: CrapOptions) =>
  ingest(options).map((finding) => {
    const crap = /CRAP (\d+\.\d+)/.exec(finding.message)?.[1] ?? 'unknown';
    return `${String(finding.symbol)} ${crap}`;
  });

const ROUTE =
  ' If this is intended, add {"rule":"crap-score-limit","paths":["never.py"],"function":"B.go","reason":"..."} to "exceptions" in nitpicker.config.json.';

describe('ingestPythonCrap', () => {
  it('flags the uncovered methods over the limit, nothing else', () => {
    const findings = ingest({ limit: 4 });

    expect(findings.map((finding) => `${finding.rule} ${String(finding.symbol)}`)).toEqual([
      'crap-score-limit top',
      'crap-score-limit B.go',
    ]);
    expect(findings[1]).toEqual({
      tool: 'crap',
      rule: 'crap-score-limit',
      path: 'never.py',
      identity: 'function:B.go',
      message: `${renderMessage(MESSAGES.crapScoreLimit, { name: 'B.go', crap: '6.00', limit: 4 })}${ROUTE}`,
      allowedForm: 'Test its uncovered branches, or split a branchy part into its own function.',
      classification: 'enforceable',
      symbol: 'B.go',
      location: { line: 2, endLine: 5 },
      ratchet: {
        key: 'function:B.go:crap',
        value: 6,
        worseMessage: `${renderMessage(GREW_MESSAGES.crap, {
          name: 'B.go',
          crap: 6,
          limit: 4,
          base: '{base}',
        })}${ROUTE}`,
        worseAllowedForm: 'Put new code in a new function and cover it with tests.',
        heldMessage: renderMessage(HELD_MESSAGES.crap, {
          name: 'B.go',
          crap: '6.00',
          limit: 4,
          base: '{base}',
        }),
      },
    });
    expect(() => parseAnalyzerReport({ findings }, 'python')).not.toThrow();
  });

  it('names a function by its qualified name, which is the name coverage.py reports, and scores the lower of line and branch coverage', () => {
    expect(scores({ limit: 2 })).toEqual([
      'A.m.inner 2.50',
      'A.m 2.00',
      'A.p 3.00',
      'A.unused 2.00',
      'top 12.00',
      'B.go 6.00',
      'coro 2.00',
    ]);
  });

  it('counts a function without statements or branches as covered', () => {
    const stubs = (limit: number) => scores({ limit }).filter((score) => score.startsWith('stub'));

    expect(stubs(1)).toEqual(['stub 1.00']);
    expect(stubs(1.01)).toEqual([]);
  });

  it('treats a file missing from the coverage report as unknown coverage', () => {
    expect(ingest({}, [entry('other.py', 'f', [1, 2])])).toEqual([
      {
        tool: 'crap',
        rule: 'crap-coverage-unknown',
        path: 'other.py',
        symbol: 'f',
        identity: 'function:f',
        message:
          'f has unknown coverage and no CRAP score: no test runs it. Add a test that calls it; for inline composition-root wiring, move it to a named function in adapters/ and test that. If this is intended, add {"rule":"crap-coverage-unknown","paths":["other.py"],"function":"f","reason":"..."} to "exceptions" in nitpicker.config.json.',
        allowedForm:
          'Add a test that calls it; for inline composition-root wiring, move it to a named function in adapters/ and test that.',
        classification: 'enforceable',
        location: { line: 1, endLine: 2 },
      },
    ]);
  });

  it('makes the coverage report paths relative to the given roots', () => {
    const coverage = fixture('crap-coverage.json').replace('"never.py"', '"/work/never.py"');
    const functions = [entry('never.py', 'coro', [8, 9])];
    const findings = ingestPythonCrap(functions, coverage, { roots: ['/work'], limit: 2 }).findings;

    expect(findings).toEqual([
      {
        tool: 'crap',
        rule: 'crap-score-limit',
        path: 'never.py',
        symbol: 'coro',
        identity: 'function:coro',
        message:
          'coro has CRAP 2.00; score must be below 2. Test its uncovered branches, or split a branchy part into its own function. If this is intended, add {"rule":"crap-score-limit","paths":["never.py"],"function":"coro","reason":"..."} to "exceptions" in nitpicker.config.json.',
        allowedForm: 'Test its uncovered branches, or split a branchy part into its own function.',
        classification: 'enforceable',
        location: { line: 8, endLine: 9 },
        ratchet: {
          key: 'function:coro:crap',
          value: 2,
          worseMessage:
            'coro CRAP rose from {base} to 2 (limit 2). Put new code in a new function and cover it with tests. If this is intended, add {"rule":"crap-score-limit","paths":["never.py"],"function":"coro","reason":"..."} to "exceptions" in nitpicker.config.json.',
          worseAllowedForm: 'Put new code in a new function and cover it with tests.',
          heldMessage:
            'coro: CRAP 2.00 (limit 2), allowed because base was {base}; any increase fails.',
        },
      },
    ]);
  });

  it('puts no line number in the identity', () => {
    expect(ingest({ limit: 4 })).toHaveLength(2);
    expect(ingest({ limit: 4 }).filter((finding) => /\d{2,}/.test(finding.identity))).toEqual([]);
  });

  it('does not take the coverage of a same-named entry whose lines lie outside the range of the function', () => {
    const shifted = functionEntries().map(({ start = 0, definition, bodyStart, end, ...rest }) => ({
      ...rest,
      start: start + 40,
      definition: definition + 40,
      bodyStart: bodyStart + 40,
      end: end + 40,
    }));

    expect(ingest({ limit: 4 }, shifted)).toEqual([]);
  });

  it('includes the source hash in the identity of a function with known coverage only', () => {
    const functions = [...functionEntries(), entry('other.py', 'f', [1, 2])];
    const [known, unknown] = ingest({ limit: 4, sourceText: () => 'abc' }, functions).filter(
      (finding) => finding.symbol !== 'top',
    );

    expect(known?.identity).toBe(`function:B.go:source:${hash('abc')}`);
    expect(unknown?.identity).toBe('function:f');
  });

  it('numbers same-named definitions among those of the same text, so adding one above does not rename another', () => {
    const sourceText = ({ start }: { start: number }) => (start === 30 ? 'setter' : 'getter');
    const coverage = JSON.stringify({
      files: { 'm.py': { executed_lines: [], missing_lines: [6, 11, 31], functions: {} } },
    });
    const identities = (starts: number[]) =>
      ingestPythonCrap(
        starts.map((start) => entry('m.py', 'A.value', [start, start + 1])),
        coverage,
        { limit: 1.5, sourceText },
      ).findings.map((finding) => finding.identity);

    const [getter, setter] = [hash('getter'), hash('setter')];

    expect(identities([10, 30])).toEqual([
      `function:A.value:source:${getter}`,
      `function:A.value:source:${setter}`,
    ]);
    expect(identities([5, 10, 30])).toEqual([
      `function:A.value:source:${getter}`,
      `function:A.value#2:source:${getter}`,
      `function:A.value:source:${setter}`,
    ]);
  });

  it('scores same-named definitions from the per-line data of their own ranges', () => {
    const functions = [
      entry('m.py', 'A.x', [6, 7]),
      entry('m.py', 'A.x', [10, 14], 2),
      entry('m.py', '_', [23, 24]),
      entry('m.py', '_', [28, 29]),
    ];
    const coverage = JSON.stringify({
      files: {
        'm.py': {
          executed_lines: [5, 6, 7, 9, 10, 11, 12, 22, 23, 24, 27, 28],
          missing_lines: [14, 29],
          executed_branches: [[11, 12]],
          missing_branches: [[11, 14]],
          functions: {
            'A.x': {
              executed_lines: [11, 12],
              missing_lines: [14],
              executed_branches: [[11, 12]],
              missing_branches: [[11, 14]],
              summary: {
                covered_lines: 2,
                num_statements: 3,
                covered_branches: 1,
                num_branches: 2,
              },
            },
            _: {
              executed_lines: [],
              missing_lines: [29],
              summary: {
                covered_lines: 0,
                num_statements: 1,
                covered_branches: 0,
                num_branches: 0,
              },
            },
          },
        },
      },
    });

    const findings = ingestPythonCrap(functions, coverage, { limit: 2 }).findings;

    expect(findings.map(({ rule, symbol, location }) => [rule, symbol, location?.line])).toEqual([
      ['crap-score-limit', 'A.x', 10],
      ['crap-score-limit', '_', 28],
    ]);
    expect(findings.map(({ message }) => /CRAP (\d+\.\d+)/.exec(message)?.[1])).toEqual([
      '2.50',
      '2.00',
    ]);
  });

  it('keeps a same-named definition out of the findings when its own lines are covered', () => {
    const functions = [entry('m.py', 'A.x', [6, 7])];
    const coverage = JSON.stringify({
      files: { 'm.py': { executed_lines: [6, 7], missing_lines: [], functions: {} } },
    });

    expect(ingestPythonCrap(functions, coverage, { limit: 2 }).findings).toEqual([]);
  });

  it('counts a function whose range holds no statement of a reported file as covered', () => {
    const functions = [entry('m.py', 'A.x', [6, 7], 4)];
    const coverage = JSON.stringify({
      files: { 'm.py': { executed_lines: [1], missing_lines: [], functions: {} } },
    });

    expect(ingestPythonCrap(functions, coverage, { limit: 5 }).findings).toEqual([]);
    expect(ingestPythonCrap(functions, coverage, { limit: 4 }).findings).toHaveLength(1);
  });

  it('scores a lambda by whether the statement that creates it ran, however it is spread over lines, and numbers repeated lambdas by their source', () => {
    const lambda = (
      name: string,
      line: number,
      complexity: number,
      statementLine: number,
    ): PythonFunctionEntry => ({
      ...entry('m.py', name, [line, line], complexity),
      bodyStart: line,
      lambda: true,
      statementLine,
    });
    const functions = [
      lambda('run.<lambda>', 5, 4, 5),
      lambda('run.<lambda>', 9, 4, 8),
      lambda('run.<lambda>', 12, 4, 12),
      lambda('run.key', 13, 1, 13),
    ];
    const coverage = JSON.stringify({
      files: { 'm.py': { executed_lines: [5, 12, 13], missing_lines: [8], functions: {} } },
    });

    const findings = ingestPythonCrap(functions, coverage, { limit: 4 }).findings;

    expect(
      findings.map(({ symbol, identity, location, message }) => [
        symbol,
        identity,
        location?.line,
        /CRAP (\d+\.\d+)/.exec(message)?.[1],
      ]),
    ).toEqual([
      ['run.<lambda>', 'function:run.<lambda>', 5, '4.00'],
      ['run.<lambda>', 'function:run.<lambda>#2', 9, '20.00'],
      ['run.<lambda>', 'function:run.<lambda>#3', 12, '4.00'],
    ]);
  });

  it('does not score an overload stub, whatever the shape of its signature', () => {
    const stub: PythonFunctionEntry = { ...entry('m.py', 'A.get', [6, 9], 3), overload: true };
    const coverage = JSON.stringify({
      files: { 'm.py': { executed_lines: [1], missing_lines: [], functions: {} } },
    });

    expect(ingestPythonCrap([stub], coverage, { limit: 1 }).findings).toEqual([]);
  });

  it('scores a branchy getter from its own lines when the setter that shares its name has none', () => {
    const functions = [entry('m.py', 'A.x', [6, 10], 5), entry('m.py', 'A.x', [12, 13])];
    const coverage = JSON.stringify({
      files: {
        'm.py': {
          executed_lines: [5, 6, 11, 12],
          missing_lines: [7, 8, 9, 10],
          executed_branches: [],
          missing_branches: [
            [7, 8],
            [7, 9],
          ],
          functions: {
            'A.x': {
              executed_lines: [],
              missing_lines: [],
              summary: {
                covered_lines: 0,
                num_statements: 0,
                covered_branches: 0,
                num_branches: 0,
              },
            },
          },
        },
      },
    });

    const findings = ingestPythonCrap(functions, coverage, { limit: 9 }).findings;

    expect(findings.map(({ symbol, location }) => [symbol, location?.line])).toEqual([['A.x', 6]]);
    expect(findings[0]?.message).toBe(
      'A.x has CRAP 30.00; score must be below 9. Test its uncovered branches, or split a branchy part into its own function. If this is intended, add {"rule":"crap-score-limit","paths":["m.py"],"function":"A.x","reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });

  it('does not score a function whose body starts on its def line', () => {
    const oneLiner = { ...entry('never.py', 'one', [8, 8], 3), bodyStart: 8 };

    expect(ingest({ limit: 1 }, [oneLiner])).toEqual([]);
  });

  it('rejects a coverage report without files', () => {
    expect(() => ingestPythonCrap([], '{}')).toThrow('must contain a files object');
  });
});

describe('matching a function to what coverage.py measured', () => {
  const scored = (files: object, functions: PythonFunctionEntry[], options: CrapOptions = {}) =>
    ingestPythonCrap(functions, JSON.stringify({ files }), { limit: 1, ...options }).findings.map(
      ({ symbol, message }) => `${String(symbol)} ${/CRAP (\d+\.\d+)/.exec(message)?.[1] ?? '?'}`,
    );
  const measured = (covered: number, lines: number[]) => ({
    executed_lines: lines,
    summary: { covered_lines: covered, num_statements: 2 },
  });
  const outer = entry('a.py', 'f', [1, 9], 2);

  it('cannot score a file outside the roots, and counts an unmeasured one as covered', () => {
    expect(
      scored({ '/elsewhere/a.py': {}, '/work/b.py': {} }, [outer, entry('b.py', 'g', [1, 3], 2)], {
        roots: ['/work'],
      }),
    ).toEqual(['f ?', 'g 2.00']);
  });

  it('takes the first of several functions of one name that lie inside the entry', () => {
    const functions = {
      f: measured(0, [5]),
      'f ': measured(2, [2]),
    };

    expect(scored({ 'a.py': { functions } }, [outer])).toEqual(['f 6.00']);
  });

  it('counts no percentage for a function whose report has no summary', () => {
    expect(scored({ 'a.py': { functions: { f: { missing_lines: [2] } } } }, [outer])).toEqual([
      'f 2.00',
    ]);
  });

  it('leaves the lines of a nested function to that function', () => {
    const files = { 'a.py': { executed_lines: [2], missing_lines: [5] } };

    expect(scored(files, [outer, entry('a.py', 'inner', [4, 6], 2)])).toEqual([
      'f 2.00',
      'inner 6.00',
    ]);
  });
});
