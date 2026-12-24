import { KOTLIN_REVIEW_EXCEPTION_RULES } from '../../catalog/kotlin/rules/kotlin-rule-list.mts';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { CATALOG_TOOLS, readCatalog } from '../../messages/rule-messages.mts';
import { INLINE_SUPPRESSION_RULE } from '../suppressions/java-suppressions.mts';
import { fieldOf, fieldsOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';
import {
  matchesRule,
  overlapPairs,
  withoutOverlaps,
  type OverlapPair,
} from './static-overlaps.mts';
import type { JavaFinding } from '../typed/java-values.mts';

const OVERLAP_PAIRS = overlapPairs();

const CHECKS = path.resolve(import.meta.dirname, '../../gradle/errorprone/checks.json');
const NITPICKER_RULESETS = [
  'pmd-ruleset.xml',
  'pmd-main-ruleset.xml',
  'pmd-test-ruleset.xml',
  'spring-ruleset.xml',
  'rules/guards-ruleset.xml',
  'rules/test-honesty-ruleset.xml',
];
const PMD_RULE = /<rule (?:name="(\w+)"|ref="category\/java\/\w+\.xml\/(\w+)")/gu;
const OWN_CHECKSTYLE_FRAGMENTS = ['rules/checkstyle-all.xml', 'rules/checkstyle-main.xml'];
const OWN_CHECKSTYLE_MODULE = /<module name="(?!SuppressionXpathSingleFilter)(\w+)">/gu;
const SIGNATURES = path.resolve(import.meta.dirname, '../../gradle/rules/forbidden-apis.txt');
const SIGNATURE_TAG = /^@defaultMessage ([a-z-]+):/gmu;
const KNOWN_RULES = [
  'errorprone/NullAway',
  `pmd/${INLINE_SUPPRESSION_RULE}`,
  ...KOTLIN_REVIEW_EXCEPTION_RULES,
  ...NITPICKER_RULESETS.flatMap((file) =>
    [
      ...readFileSync(path.resolve(import.meta.dirname, '../../gradle', file), 'utf8').matchAll(
        PMD_RULE,
      ),
    ].map(([, name, ref]) => `pmd/${name ?? ref ?? ''}`),
  ),
  ...OWN_CHECKSTYLE_FRAGMENTS.flatMap((file) =>
    [
      ...readFileSync(path.resolve(import.meta.dirname, '../../gradle', file), 'utf8').matchAll(
        OWN_CHECKSTYLE_MODULE,
      ),
    ].map(([, name]) => `checkstyle/${name ?? ''}`),
  ),
  ...textsOf(fieldOf(parseJson(readFileSync(CHECKS, 'utf8')), 'suppressible')).map(
    (check) => `errorprone/${check}`,
  ),
  ...[...readFileSync(SIGNATURES, 'utf8').matchAll(SIGNATURE_TAG)].map(
    ([, tag]) => `forbiddenapis/${tag ?? ''}`,
  ),
  ...CATALOG_TOOLS.flatMap((tool) =>
    Object.keys(fieldsOf(readCatalog(tool))).map((rule) => `${tool}/${rule}`),
  ),
];
const TOOLS =
  /^(?:(?:pmd|spotbugs|errorprone|checkstyle|kotlin-source)\/[A-Za-z0-9_*]+|forbiddenapis\/[a-z-]+)$/u;
const SOURCE = [
  'package demo;',
  'public class A {',
  '  private int f;',
  '  void m() {',
  '    f = 1;',
  '    f = 2;',
  '  }',
  '  void n() {',
  '    f = 3;',
  '  }',
  '}',
  'class B {',
  '  private int f;',
  '}',
  '/**',
  ' * @author x',
  ' */',
  'class C {}',
  '/** D. */',
  'class D {}',
  'class E {',
  '  void m() {',
  '    try {',
  '      run();',
  '    } catch (InterruptedException',
  '        e) {',
  '    }',
  '    try {',
  '      run();',
  '    } catch (IllegalStateException e) {',
  '    }',
  '  }',
  '}',
].join('\n');

function at(
  printedRule: string,
  line?: number,
  extra: Readonly<Record<string, unknown>> = {},
): JavaFinding {
  const [tool = '', ...rule] = printedRule.replace('*', 'X').split('/');
  return {
    tool,
    rule: rule.join('/'),
    path: 'src/A.java',
    ...(line === undefined ? {} : { location: { line } }),
    ...extra,
  };
}

type Scoped = {
  readonly primary: number;
  readonly primaryExtra?: Readonly<Record<string, unknown>>;
  readonly covered: Readonly<Record<string, unknown>>;
  readonly apart: Readonly<Record<string, unknown>>;
};

const SCOPED: Readonly<Record<OverlapPair['scope'], Scoped>> = {
  line: { primary: 5, covered: { line: 5 }, apart: { line: 6 } },
  member: { primary: 5, covered: { line: 6 }, apart: { line: 9 } },
  class: { primary: 5, covered: { line: 9 }, apart: { line: 13 } },
  javadoc: { primary: 16, covered: { line: 15 }, apart: { line: 19 } },
  catch: { primary: 25, covered: { line: 26 }, apart: { line: 30 } },
  file: { primary: 5, covered: { line: 13 }, apart: { line: 5, path: 'src/Other.java' } },
  field: { primary: 3, covered: { symbol: 'demo.A.f' }, apart: { symbol: 'demo.B.f' } },
  variable: {
    primary: 5,
    primaryExtra: { message: "Avoid unused local variables such as 'x'." },
    covered: { line: 5, message: "The initializer for variable 'x' is never used" },
    apart: { line: 5, message: "The initializer for variable 'y' is never used" },
  },
};

function secondaryAt(
  rule: string,
  { line, ...extra }: Readonly<Record<string, unknown>>,
): JavaFinding {
  return at(rule, typeof line === 'number' ? line : undefined, extra);
}

function readSource(file: string): string | undefined {
  return file === 'src/A.java' ? SOURCE : undefined;
}
const cases = OVERLAP_PAIRS.flatMap(({ primary, secondary, scope }) =>
  secondary.map((rule): [string, string, OverlapPair['scope']] => [rule, primary[0] ?? '', scope]),
);

describe('overlap pairs', () => {
  it('name printed rules of the tools, in known scopes, with no rule depending on itself', () => {
    const rules = OVERLAP_PAIRS.flatMap(({ primary, secondary }) => [...primary, ...secondary]);
    function coveredBy(rule: string): string[] {
      return OVERLAP_PAIRS.filter(({ secondary }) => matchesRule(secondary, rule)).flatMap(
        ({ primary }) => primary,
      );
    }
    function reaches(from: string, target: string): boolean {
      const pending = coveredBy(from);
      const seen = new Set<string>();
      for (const next of pending) {
        if (next === target) {
          return true;
        }
        if (!seen.has(next)) {
          seen.add(next);
          pending.push(...coveredBy(next));
        }
      }
      return false;
    }

    expect(rules.filter((rule) => !TOOLS.test(rule))).toStrictEqual([]);
    expect(OVERLAP_PAIRS.filter(({ scope }) => !(scope in SCOPED))).toStrictEqual([]);
    expect(rules.filter((rule) => reaches(rule, rule))).toStrictEqual([]);
  });

  it('name printed rules: Checkstyle ids, catalog and own PMD rules, Error Prone checks, forbiddenapis tags', () => {
    const rules = OVERLAP_PAIRS.flatMap(({ primary, secondary }) => [...primary, ...secondary]);

    expect(
      rules.filter((rule) => !KNOWN_RULES.some((known) => matchesRule([rule], known))),
    ).toStrictEqual([]);
  });

  it.each(cases)(
    'drops %s where %s is reported, in the same %s only',
    (secondary, primary, scope) => {
      const { primary: line, primaryExtra, covered, apart } = SCOPED[scope];
      const reported = at(primary, line, primaryExtra);
      const kept = secondaryAt(secondary, apart);

      expect(
        withoutOverlaps([reported, secondaryAt(secondary, covered), kept], { readSource }),
      ).toStrictEqual([reported, kept]);
    },
  );

  it('keeps a secondary whose only primary is itself dropped', () => {
    const findings = [
      at('errorprone/ReturnFromVoid', 5),
      at('checkstyle/JavadocMethod', 5),
      at('errorprone/InvalidParam', 5),
    ];

    expect(withoutOverlaps(findings, { readSource })).toStrictEqual([findings[0], findings[2]]);
  });

  it('reports a tab once: drops Indentation on a line FileTabCharacter reports, keeps other lines', () => {
    const tab = at('checkstyle/FileTabCharacter', 5);
    const sameLine = at('checkstyle/Indentation', 5);
    const otherLine = at('checkstyle/Indentation', 6);

    expect(withoutOverlaps([tab, sameLine, otherLine], { readSource })).toStrictEqual([
      tab,
      otherLine,
    ]);
  });
});

describe('overlap pairs that cannot be applied', () => {
  it('refuses a data file that names an unknown scope', () => {
    const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-overlaps-'));
    const file = path.join(folder, 'overlap-pairs.json');
    writeFileSync(file, JSON.stringify([{ primary: [], secondary: [], scope: 'module' }]));

    expect(() => overlapPairs(file)).toThrow('overlap-pairs.json names an unknown scope: module');
    rmSync(folder, { recursive: true, force: true });
  });

  const pairAt = (scope: OverlapPair['scope']): [string, string] => {
    const pair = OVERLAP_PAIRS.find((candidate) => candidate.scope === scope);
    return [pair?.primary[0] ?? '', pair?.secondary[0] ?? ''];
  };

  it.each<[OverlapPair['scope'], Readonly<Record<string, unknown>>, number | undefined]>([
    ['variable', { message: 'no quoted name' }, 5],
    ['variable', {}, 5],
    ['line', {}, undefined],
    ['field', { symbol: 'f' }, undefined],
    ['member', { path: 'src/Missing.java' }, 5],
  ])('keeps both findings when the %s key of %j cannot be built', (scope, extra, line) => {
    const [primary, secondary] = pairAt(scope);
    const findings = [at(primary, line, extra), at(secondary, line, extra)];

    expect(withoutOverlaps(findings, { readSource })).toStrictEqual(findings);
  });

  it('reads no source when none is given', () => {
    const [primary, secondary] = pairAt('member');
    const findings = [at(primary, 5), at(secondary, 6)];

    expect(withoutOverlaps(findings)).toStrictEqual(findings);
  });
});
