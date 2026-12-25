import { describe, expect, it } from 'vitest';
import { engineFindings, HAND_BACK_RULE } from '../engine-rows.mts';
import { isEngineReport, javaReport, lintRows } from './engine-report.mts';
import { fieldOf } from '../../values/readers.mts';

const ENGINE = { name: 'nitpicker-engine', version: '0.0.1' };

describe('the findings report of typescript-lint', () => {
  const report = {
    schemaVersion: 1,
    engine: ENGINE,
    command: 'typescript-lint',
    findings: [
      { file: 'a.ts', rule: 'no-var', line: 1, column: 1, message: 'var' },
      {
        file: 'a.ts',
        rule: 'prefer-const',
        line: 2,
        column: 5,
        endLine: 2,
        endColumn: 9,
        message: 'const',
        data: { conditions: [['option', 'x']], fix: { range: [1, 2], text: '' } },
      },
    ],
    handBacks: [
      { file: 'b.ts', rules: ['*'], reason: 'unparsed', detail: 'cannot parse' },
      {
        file: 'c.ts',
        rules: ['strict-boolean-expressions'],
        reason: 'no-types',
        detail: 'no project',
      },
    ],
  };

  it('reads as the rows nitpicker reads, hand-backs as marker rows', () => {
    expect(lintRows(report)).toStrictEqual([
      ['a.ts', 'no-var', 1, 1, 'var'],
      ['a.ts', 'prefer-const', 2, 5, 'const', 2, 9, [['option', 'x']], { range: [1, 2], text: '' }],
      ['b.ts', '!parse', 1, 1, 'cannot parse'],
      ['c.ts', '!types', 1, 1, 'no project'],
    ]);
    expect(engineFindings(report).map(({ rule, end }) => [rule, end])).toStrictEqual([
      ['no-var', undefined],
      ['prefer-const', { line: 2, column: 9 }],
      ['!parse', undefined],
      ['!types', undefined],
    ]);
  });

  it('names the reason of a hand-back that has no detail, and the rules of one not answered', () => {
    const handBacks = [
      { file: 'd.ts', rules: ['*'], reason: 'no-types' },
      { file: 'e.ts', rules: ['a', 'b'], reason: 'not-answered' },
    ];

    expect(lintRows({ ...report, findings: [], handBacks })).toStrictEqual([
      ['d.ts', '!types', 1, 1, 'no-types'],
      ['e.ts', HAND_BACK_RULE, 1, 1, 'a,b'],
    ]);
  });

  it('refuses a report of another schema version', () => {
    expect(() => isEngineReport({ schemaVersion: 2 })).toThrow(
      new TypeError('nitpicker-engine wrote a report of schemaVersion 2, not 1'),
    );
  });

  it('refuses what is no findings report', () => {
    const rows = [['a.ts', 'no-var', 1, 1, 'var']];

    expect(isEngineReport(rows)).toBe(false);
    expect(() => lintRows(rows)).toThrow(
      new TypeError('nitpicker-engine wrote no findings report'),
    );
  });
});

describe('the findings report of a Java run', () => {
  it('reads as the Java report nitpicker reads', () => {
    const report = {
      schemaVersion: 1,
      engine: ENGINE,
      command: 'java',
      language: 'java',
      files: 3,
      lines: 30,
      findings: [
        {
          file: 'A.java',
          rule: 'EI_EXPOSE_REP',
          line: 4,
          column: 3,
          message: 'exposes',
          data: { symbol: 'A.f()', priority: 2, arguments: ['x'] },
        },
      ],
      handBacks: [
        { file: 'B.java', rules: ['*'], reason: 'unparsed' },
        { file: 'C.java', rules: ['SystemOut', 'NullAway'], reason: 'not-answered' },
      ],
      functions: [],
      duplicates: [],
    };

    expect(javaReport(report)).toStrictEqual({
      language: 'java',
      files: 3,
      lines: 30,
      functions: [],
      duplicates: [],
      syntaxErrorFiles: ['B.java'],
      findings: [
        {
          file: 'A.java',
          line: 4,
          column: 3,
          rule: 'EI_EXPOSE_REP',
          message: 'exposes',
          symbol: 'A.f()',
          priority: 2,
          arguments: ['x'],
        },
        { file: 'C.java', line: 1, column: 1, rule: HAND_BACK_RULE, message: 'SystemOut,NullAway' },
      ],
    });
  });

  it('keeps where a java finding ends when the engine gives an end', () => {
    const finding = {
      file: 'A.java',
      rule: 'custom/x',
      line: 4,
      column: 3,
      endLine: 6,
      endColumn: 2,
      message: 'm',
    };
    const report = {
      schemaVersion: 1,
      engine: ENGINE,
      command: 'java',
      findings: [finding],
      handBacks: [],
    };

    expect(fieldOf(javaReport(report), 'findings')).toStrictEqual([
      {
        file: 'A.java',
        line: 4,
        column: 3,
        rule: 'custom/x',
        message: 'm',
        endLine: 6,
        endColumn: 2,
      },
    ]);
  });

  it('refuses what is no findings report', () => {
    expect(() => javaReport({ findings: [], syntaxErrorFiles: [] })).toThrow(
      new TypeError('nitpicker-engine wrote no findings report'),
    );
  });
});
