import { describe, expect, it } from 'vitest';
import {
  applyFindingExceptions,
  type ExceptionEntry,
} from '../../exceptions/finding-exceptions.mts';
import { withExceptionRoutes, type RoutedFinding } from '../../exceptions/routes.mts';
import {
  declarationLine,
  hash,
  nameFreeHash,
  ruleFindingFactory,
} from '../../rules/finding-parts.mts';
import { exceptionMatcher } from '../../rules/exceptions.mts';
import { compactJsonLines } from '../../values/json/pieces/json-pieces.mts';
import { compactMetricFindings } from '../metric-groups.mts';
import cases from './row-cases.json' with { type: 'json' };

type Reported = RoutedFinding & { readonly identity: string };
type Cases = {
  readonly hashes: Readonly<Record<string, string>>;
  readonly nameFree: readonly {
    readonly text: string;
    readonly name: string;
    readonly hash: string;
  }[];
  readonly declarations: Readonly<Record<string, string>>;
  readonly ruled: {
    readonly exceptions: readonly ExceptionEntry[];
    readonly reportOnly: string;
    readonly inputs: readonly {
      readonly rule: string;
      readonly path: string;
      readonly identity: string;
      readonly message: string;
      readonly occurrence?: number;
    }[];
    readonly findings: readonly unknown[];
  };
  readonly reports: readonly {
    readonly name: string;
    readonly repeated?: number;
    readonly exceptions: readonly ExceptionEntry[];
    readonly findings: readonly Reported[];
    readonly failures: readonly Reported[];
    readonly runNotes?: readonly unknown[];
    readonly lines: readonly string[];
  }[];
};

const CASES: Cases = cases;

describe('the rows that the engine writes too', () => {
  it('hashes text', () => {
    const texts = Object.keys(CASES.hashes);

    expect(Object.fromEntries(texts.map((text) => [text, hash(text)]))).toEqual(CASES.hashes);
  });

  it.each(CASES.nameFree)('leaves $name out of a hash', ({ text, name, hash: expected }) => {
    expect(nameFreeHash(text, name)).toBe(expected);
  });

  it('finds the line that declares', () => {
    const texts = Object.keys(CASES.declarations);

    expect(Object.fromEntries(texts.map((text) => [text, declarationLine(text)]))).toEqual(
      CASES.declarations,
    );
  });

  it('counts and words the findings of a rule', () => {
    const { exceptions, reportOnly, inputs, findings } = CASES.ruled;
    const isExcepted = exceptionMatcher(exceptions);
    const ruled = ruleFindingFactory(
      { analyzerName: 'structure', isExcepted },
      (rule) => rule === reportOnly,
    );

    expect(inputs.flatMap(ruled)).toEqual(findings);
  });

  it.each(CASES.reports)(
    'writes $name',
    ({ repeated = 1, exceptions, findings, failures, runNotes, lines }) => {
      const all = Array.from({ length: repeated }, () => findings).flat();
      const kept = applyFindingExceptions(withExceptionRoutes(all), exceptions);
      const report = { findings: compactMetricFindings([...kept, ...failures]), runNotes };
      const written = `${[...compactJsonLines(report)].join('')}\n`.split('\n');

      expect([...new Set(written)]).toEqual(lines);
    },
  );
});
