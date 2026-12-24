import { ENUM_PREDICATE_RULE } from '../../../../catalog/rules/review-rule-names.mts';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { routeOf, routed, run, summary } from '../test-support/facts.mts';
import type { Loose } from '../test-support/loose-facts.mts';
import { file, importOf, klass } from '../test-support/loose-facts.mts';
import { enumMessage, enumPredicateFindings } from './enum-predicates.mts';

const status = klass('Status', { kind: 'enum', entries: ['NEW', 'PAID', 'SHIPPED', 'CANCELLED'] });
const comparison = (left: string, right: string, stability: Loose = {}) => ({
  left,
  right,
  leftStable: true,
  rightStable: true,
  ...stability,
});
const chain = (comparisons: unknown[], overrides: Loose = {}) => ({
  kind: 'chain',
  line: 4,
  symbol: 'isSettled',
  negated: false,
  holder: 'return',
  comparisons,
  ...overrides,
});
const membership = (elements: string[], overrides: Loose = {}) => ({
  kind: 'membership',
  line: 6,
  symbol: 'isOpen',
  holder: 'return',
  subject: 'status',
  subjectStable: true,
  elements,
  ...overrides,
});

const roots: string[] = [];
afterAll(() => {
  for (const root of roots) {
    rmSync(root, { recursive: true, force: true });
  }
});

function findingsFor(predicates: unknown[], extra: Loose = {}, options: Loose = {}) {
  const files = [
    file({ file: 'src/main/kotlin/demo/Status.kt', classes: [status] }),
    file({ predicates, ...extra }),
  ];
  return run(enumPredicateFindings, files, options);
}

const SETTLED = chain([
  comparison('status', 'Status.PAID'),
  comparison('status', 'Status.SHIPPED'),
]);

describe('enumMessage', () => {
  it('keeps a dollar sign in the type name as written', () => {
    expect(enumMessage('Cash$&')).toBe(enumMessage('Cash').replaceAll('Cash', () => 'Cash$&'));
  });
});

describe('exhaustive enum predicate in Kotlin', () => {
  it('reports a subset chain over a project enum with the Java rule id and exception route', () => {
    const findings = findingsFor([SETTLED]);

    expect(summary(findings)).toEqual([`${ENUM_PREDICATE_RULE} isSettled 4`]);
    expect(findings[0]?.tool).toBe('pmd');
    expect(findings[0]?.message).toBe(routed(enumMessage('Status'), ENUM_PREDICATE_RULE));
    expect(routeOf(findings[0]?.message ?? '')).toBe(
      'If this is intended, add {"rule":"pmd/ExhaustiveEnumPredicate","paths":["src/main/kotlin/demo/Sample.kt"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });

  it('reports a membership test in setOf and a negated chain with !=', () => {
    const findings = findingsFor([
      membership(['Status.NEW', 'Status.PAID']),
      chain([comparison('status', 'Status.NEW'), comparison('Status.PAID', 'status')], {
        negated: true,
        line: 9,
        symbol: 'isOther',
      }),
    ]);

    expect(summary(findings)).toEqual([
      `${ENUM_PREDICATE_RULE} isOpen 6`,
      `${ENUM_PREDICATE_RULE} isOther 9`,
    ]);
  });

  it('reports a when over some entries whose else yields the other Boolean', () => {
    const when = (elements: string[], overrides: Loose = {}) =>
      membership(elements, { kind: 'when', symbol: 'isPending', line: 12, ...overrides });
    const findings = findingsFor([
      when(['Status.NEW', 'Status.PAID']),
      when(['Status.NEW', 'Status.PAID', 'Status.SHIPPED', 'Status.CANCELLED'], { line: 14 }),
      when(['Status.NEW', 'Status.PAID'], { holder: 'other', line: 16 }),
      when(['Status.NEW', 'Status.PAID'], { subjectStable: false, line: 18 }),
    ]);

    expect(summary(findings)).toEqual([`${ENUM_PREDICATE_RULE} isPending 12`]);
  });

  it('allows a chain that lists every entry, an enum of fewer than three entries and a repeated entry', () => {
    const all = chain(
      ['NEW', 'PAID', 'SHIPPED', 'CANCELLED'].map((name) => comparison('status', `Status.${name}`)),
    );
    const small = klass('Flag', { kind: 'enum', entries: ['ON', 'OFF'] });
    const files = [
      file({ file: 'src/main/kotlin/demo/Flag.kt', classes: [small] }),
      file({
        predicates: [
          all,
          chain([comparison('flag', 'Flag.ON'), comparison('flag', 'Flag.ON')]),
          chain([comparison('status', 'Status.PAID'), comparison('status', 'Status.PAID')]),
        ],
      }),
      file({ file: 'src/main/kotlin/demo/Status.kt', classes: [status] }),
    ];

    expect(run(enumPredicateFindings, files)).toEqual([]);
  });

  it('allows a predicate used as an if condition, a subject that is a call, and mixed subjects', () => {
    const findings = findingsFor([
      chain(SETTLED.comparisons, { holder: 'other' }),
      chain([
        comparison('order.status()', 'Status.PAID', { leftStable: false }),
        comparison('order.status()', 'Status.SHIPPED', { leftStable: false }),
      ]),
      chain([comparison('status', 'Status.PAID'), comparison('other', 'Status.SHIPPED')]),
      membership(['Status.NEW', 'Status.PAID'], { subjectStable: false }),
    ]);

    expect(findings).toEqual([]);
  });

  it('allows comparisons over an enum of a library, or an enum name declared twice with different entries', () => {
    const other = klass('Status', { kind: 'enum', entries: ['A', 'B', 'C'] });
    const twice = [
      file({ file: 'src/main/kotlin/one/Status.kt', package: 'one', classes: [status] }),
      file({ file: 'src/main/kotlin/two/Status.kt', package: 'two', classes: [other] }),
      file({ file: 'src/main/kotlin/demo/Use.kt', package: 'demo', predicates: [SETTLED] }),
    ];

    expect(
      findingsFor([
        chain([comparison('mode', 'RoundingMode.UP'), comparison('mode', 'RoundingMode.DOWN')]),
      ]),
    ).toEqual([]);
    expect(run(enumPredicateFindings, twice)).toEqual([]);
  });

  it('resolves an entry imported from the enum, with or without a star import', () => {
    const single = file({
      imports: [
        { path: 'demo.Status.PAID', all: false },
        { path: 'demo.Status.SHIPPED', all: false },
      ],
      predicates: [chain([comparison('status', 'PAID'), comparison('status', 'SHIPPED')])],
    });
    const star = file({
      imports: [{ path: 'demo.Status', all: true }],
      predicates: [chain([comparison('status', 'PAID'), comparison('status', 'SHIPPED')])],
    });
    const statusFile = file({ file: 'src/main/kotlin/demo/Status.kt', classes: [status] });

    expect(run(enumPredicateFindings, [statusFile, single])).toHaveLength(1);
    expect(run(enumPredicateFindings, [statusFile, star])).toHaveLength(1);
  });

  it('resolves a backticked entry, qualified or imported', () => {
    const quoted = klass('Phase', { kind: 'enum', entries: ['in', 'is', 'done', 'new phase'] });
    const phaseFile = file({ file: 'src/main/kotlin/demo/Phase.kt', classes: [quoted] });
    const qualified = file({
      predicates: [
        chain([comparison('phase', 'Phase.`in`'), comparison('phase', 'Phase.`new phase`')]),
      ],
    });
    const imported = file({
      imports: [
        { path: 'demo.Phase.in', all: false },
        { path: 'demo.Phase.is', all: false },
      ],
      predicates: [chain([comparison('phase', '`in`'), comparison('phase', '`is`')])],
    });
    const every = file({
      predicates: [
        chain(
          ['`in`', '`is`', 'done', '`new phase`'].map((name) =>
            comparison('phase', `Phase.${name}`),
          ),
        ),
      ],
    });

    expect(run(enumPredicateFindings, [phaseFile, qualified])).toHaveLength(1);
    expect(run(enumPredicateFindings, [phaseFile, imported])).toHaveLength(1);
    expect(run(enumPredicateFindings, [phaseFile, every])).toEqual([]);
  });

  it('knows an enum declared in a Java source file of the project', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-enums-'));
    roots.push(root);
    mkdirSync(path.join(root, 'src/main/java/demo'), { recursive: true });
    writeFileSync(
      path.join(root, 'src/main/java/demo/Level.java'),
      'package demo;\npublic enum Level { LOW, MID, HIGH }\n',
    );
    const use = file({
      predicates: [chain([comparison('level', 'Level.LOW'), comparison('level', 'Level.MID')])],
    });

    expect(summary(run(enumPredicateFindings, [use], { projectRoot: root }))).toEqual([
      `${ENUM_PREDICATE_RULE} isSettled 4`,
    ]);
  });

  it('ignores test sources', () => {
    const findings = run(enumPredicateFindings, [
      file({ file: 'src/main/kotlin/demo/Status.kt', classes: [status] }),
      file({ file: 'src/test/kotlin/demo/UseTest.kt', test: true, predicates: [SETTLED] }),
    ]);

    expect(findings).toEqual([]);
  });

  it('finds an enum declared in another module through the project facts', () => {
    const sibling = file({ file: 'other/src/main/kotlin/demo/Status.kt', classes: [status] });
    const files = [file({ predicates: [SETTLED] })];

    expect(run(enumPredicateFindings, files, { declaredIn: [...files, sibling] })).toHaveLength(1);
    expect(run(enumPredicateFindings, files)).toEqual([]);
  });
});

describe('enum declarations reached through other imports', () => {
  const symbols = (predicates: unknown[], extra: Loose) =>
    findingsFor(predicates, extra).map(({ symbol }) => symbol);
  const imported = (path: string, all = false) => ({ path, alias: undefined, all });
  const bare = membership(['PAID', 'SHIPPED']);

  it('reads a qualified constant of an enum in another package without its import', () => {
    expect(
      symbols([SETTLED], { package: 'other', imports: [imported('unrelated.Thing')] }),
    ).toEqual(['isSettled']);
  });

  it('takes bare constants from the one wildcard import of an enum', () => {
    const imports = [imported('demo.Status', true), imported('kotlinx.coroutines', true)];

    expect(symbols([bare], { imports })).toEqual(['isOpen']);
    expect(symbols([bare], { imports: [imported('kotlinx.coroutines', true)] })).toEqual([]);
  });

  it('takes bare constants from their single imports', () => {
    const imports = [imported('demo.Status.PAID'), imported('demo.Status.SHIPPED')];

    expect(symbols([bare], { imports })).toEqual(['isOpen']);
  });

  it('skips an enum recorded without entries and a file without predicates', () => {
    const files = [
      file({
        file: 'src/main/kotlin/demo/Empty.kt',
        classes: [klass('Status', { kind: 'enum', entries: undefined })],
        predicates: undefined,
      }),
      file({ predicates: [SETTLED] }),
    ];

    expect(run(enumPredicateFindings, files)).toEqual([]);
  });
});

describe('same-named enums in two packages', () => {
  it('reads the enum of a star-imported package', () => {
    const other = klass('Status', { kind: 'enum', entries: ['OPEN', 'CLOSED'] });
    const files = [
      file({ file: 'a/Status.kt', package: 'a', classes: [status] }),
      file({ file: 'b/Status.kt', package: 'b', classes: [other] }),
    ];
    const user = (path: string) =>
      file({ predicates: [SETTLED], imports: [importOf(path, { all: true })] });
    const found = (path: string) => summary(run(enumPredicateFindings, [...files, user(path)]));

    expect(found('a')).toEqual([`${ENUM_PREDICATE_RULE} isSettled 4`]);
    expect(found('c')).toEqual([]);
  });
});
