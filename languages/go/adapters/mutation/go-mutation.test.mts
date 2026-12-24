import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { createGoAnalyzers, GO_MUTATION_ANALYZER_NAME } from '../go-analyzer.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { readMutationFindings } from './go-mutation.mts';
import { baselineRun, packagesOf, runMutant, runnersOf, testersOf } from './mutation-run.mts';
import { createGoContext } from '../go-steps.mts';
import { onChangedLine } from './mutation-scope.mts';

const roots: string[] = [];

function snapshot(results: readonly object[], weakened: readonly object[] = []) {
  const root = mkdtempSync(path.join(tmpdir(), 'go-mutation-'));
  roots.push(root);
  mkdirSync(path.join(root, 'shop'));
  writeFileSync(
    path.join(root, 'shop/fee.go'),
    'package shop\n\nfunc Fee(total int) int {\n\tif total > 100 {\n\t\treturn 5\n\t}\n\treturn 0\n}\n',
  );
  writeFileSync(path.join(root, 'mutation.json'), JSON.stringify({ results, weakened }));
  return { projectRoot: root, reportRoot: root };
}

function mutant(overrides: object) {
  return {
    file: 'shop/fee.go',
    line: 4,
    column: 11,
    start: 50,
    end: 51,
    operator: 'EqualityOperator',
    original: '>',
    replacement: '>=',
    function: 'Fee',
    changed: true,
    ...overrides,
  };
}

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('Go mutation findings', () => {
  it('reports the escaped mutants of changed lines, numbering equal mutants of a function', () => {
    const findings = readMutationFindings(
      snapshot([
        mutant({ status: 'Survived' }),
        mutant({ status: 'Survived', line: 4, column: 30 }),
        mutant({ status: 'Killed', replacement: '<=' }),
        mutant({ status: 'NoCoverage', operator: 'ConditionalExpression', replacement: 'true' }),
        mutant({ status: 'Survived', changed: false }),
        mutant({ status: 'CompileError', operator: 'RemovedCall', replacement: '' }),
      ]),
    );
    expect(
      findings
        .filter(({ classification }) => classification === 'enforceable')
        .map(({ rule, identity, symbol, location, anchor }) => ({
          rule,
          identity,
          symbol,
          location,
          anchored: fieldOf(anchor, 'requireUnchangedLine'),
        })),
    ).toEqual([
      {
        rule: 'mutant-survived',
        identity: 'Fee|EqualityOperator|>→>=#1',
        symbol: 'Fee',
        location: { line: 4, column: 11 },
        anchored: true,
      },
      {
        rule: 'mutant-survived',
        identity: 'Fee|EqualityOperator|>→>=#2',
        symbol: 'Fee',
        location: { line: 4, column: 30 },
        anchored: true,
      },
      {
        rule: 'mutant-nocoverage',
        identity: 'Fee|ConditionalExpression|>→true#1',
        symbol: 'Fee',
        location: { line: 4, column: 11 },
        anchored: true,
      },
    ]);
    expect(
      findings
        .filter(({ rule }) => rule === 'mutation-summary')
        .map(({ identity, metric }) => `${identity} ${String(fieldOf(metric, 'value'))}`),
    ).toEqual([
      'status:Survived 2',
      'status:Killed 1',
      'status:NoCoverage 1',
      'status:CompileError 1',
    ]);
  });

  it('keeps the weakened-test findings and says which failing packages left mutants untested', () => {
    const weakened = {
      tool: GO_MUTATION_ANALYZER_NAME,
      rule: 'mutant-survived',
      identity: 'weakened|x',
    };
    const findings = readMutationFindings(
      snapshot(
        [
          mutant({ status: 'Skipped', failing: ['example.com/shop/shop'] }),
          mutant({ status: 'Skipped', failing: ['example.com/shop/api'], line: 7 }),
        ],
        [weakened],
      ),
    );
    expect(
      findings
        .filter(({ rule }) => rule !== 'mutation-summary')
        .map(({ rule, identity, message, classification }) => ({
          rule,
          identity,
          message,
          classification,
        })),
    ).toEqual([
      {
        rule: 'mutant-survived',
        identity: 'weakened|x',
        message: undefined,
        classification: undefined,
      },
      {
        rule: 'mutation-skipped',
        identity: 'mutation-skipped:failing-tests',
        message:
          'Mutation testing skipped 2 mutants: the tests of example.com/shop/api, example.com/shop/shop fail. Fix the tests and rerun.',
        classification: 'descriptive',
      },
    ]);
  });

  it('mutates every line without a base and only the changed lines with one', () => {
    const scope = { all: false, changed: new Map([['shop/fee.go', [[4, 5]]]]) };
    expect(
      [mutant({ line: 4 }), mutant({ line: 6 }), mutant({ file: 'shop/rate.go' })].map(
        (entry): unknown => onChangedLine(scope, entry),
      ),
    ).toEqual([true, false, false]);
    expect(onChangedLine({ all: true }, mutant({ line: 6 }))).toBe(true);
    expect(onChangedLine(scope, mutant({ line: 2, endLine: 4 }))).toBe(true);
  });

  it('runs mutation as an analyzer of its own after the go analyzer, so it can be disabled', () => {
    const [go, mutation] = createGoAnalyzers({});
    expect([
      go?.name,
      mutation?.name,
      fieldOf(mutation, 'dependencies'),
      mutation?.reportedTools,
    ]).toEqual(['go', GO_MUTATION_ANALYZER_NAME, ['go'], [GO_MUTATION_ANALYZER_NAME]]);
    expect(
      mutation
        ?.createInvocation({ projectRoot: '/p', toolRoot: '/t', baselineMovesFile: undefined })
        .args.slice(1),
    ).toEqual(['go-analyzer', '--project-root', '/p', '--part', GO_MUTATION_ANALYZER_NAME]);
  });

  it('reads a timeout from any test of the run, since parallel tests print the panic elsewhere', () => {
    const context = snapshot([]);
    const events = [
      { Action: 'run', Package: 'example.com/shop/shop', Test: 'TestSpin' },
      {
        Action: 'output',
        Package: 'example.com/shop/shop',
        Test: 'TestSpin',
        Output: 'panic: test timed out after 30s\n',
      },
      { Action: 'pass', Package: 'example.com/shop/shop', Test: 'TestSpin' },
      { Action: 'fail', Package: 'example.com/shop/shop' },
    ];
    const calls: string[][] = [];
    const spawn = (_program: string, args: readonly string[]) => {
      calls.push(args.filter((arg) => !arg.startsWith('-overlay=')));
      return { status: 1, stdout: events.map((event) => JSON.stringify(event)).join('\n') };
    };
    const status = runMutant(
      { ...context, spawn, environment: {}, settings: {} },
      {
        mutant: mutant({}),
        directory: '0',
        packages: ['example.com/shop/shop'],
        seconds: new Map([['example.com/shop/shop', 12]]),
        root: undefined,
      },
    );
    expect([status, calls]).toEqual([
      'Timeout',
      [
        [
          'test',
          '-json',
          '-vet=off',
          '-count=1',
          '-failfast',
          '-timeout=60s',
          'example.com/shop/shop',
        ],
      ],
    ]);
  });
});

describe('Go mutation summaries of many packages', () => {
  it('names five failing packages and the capped files, and counts the rest', () => {
    const failing = ['a', 'b', 'c', 'd', 'e', 'f'];
    const root = snapshot([mutant({ status: 'Skipped', failing, function: undefined })]);
    writeFileSync(
      path.join(root.reportRoot, 'mutation.json'),
      JSON.stringify({
        results: [mutant({ status: 'Skipped', failing })],
        weakened: [],
        capped: failing,
      }),
    );
    const messages = readMutationFindings(root).map(({ message }) => message);
    expect(messages).toEqual([
      'Mutation testing skipped 1 mutant: the tests of a, b, c, d, e and 1 more fail. Fix the tests and rerun.',
      'The changed tests sit next to more than 10 files, so weaker tests were not checked in a, b, c, d, e and 1 more. Run `nitpicker --all` to mutate every file.',
      'Skipped mutants',
    ]);
  });

  it('keys a mutant outside a function of a file that is gone without an anchor', () => {
    const gone = mutant({ status: 'Survived', file: 'shop/gone.go', function: undefined });
    const [finding] = readMutationFindings(snapshot([gone]));
    expect(finding).not.toHaveProperty('symbol');
    expect(finding).not.toHaveProperty('anchor');
  });
});

describe('mutant files and their runners', () => {
  it('refuses a mutant file outside the module', () => {
    const project = snapshot([]);
    const context = { ...project, environment: {}, settings: {} };

    expect(() =>
      runMutant(context, {
        mutant: mutant({ file: '../fee.go' }),
        directory: 'one',
        packages: [],
        seconds: new Map(),
      }),
    ).toThrow(`../fee.go is outside ${project.projectRoot}`);
  });

  it('counts a run that printed nothing as a compile error', () => {
    const project = snapshot([]);
    const spawn = () => ({ status: 1 });

    const status = runMutant(
      { ...project, spawn, environment: {}, settings: {} },
      { mutant: mutant({}), directory: '0', packages: [], seconds: new Map() },
    );

    expect(status).toBe('CompileError');
  });

  it('counts a mutant as killed when a test of a package that built fails', () => {
    const project = snapshot([]);
    const failure = { Action: 'fail', Package: 'example.com/shop/shop', Test: 'TestFee' };
    const spawn = () => ({ status: 1, stdout: JSON.stringify(failure) });

    const status = runMutant(
      { ...project, spawn, environment: {}, settings: {} },
      { mutant: mutant({}), directory: '0', packages: [], seconds: new Map() },
    );

    expect(status).toBe('Killed');
  });

  it('finds no runner for a file of no package', () => {
    const packages = { files: new Map(), tested: new Set<string>() };
    expect(runnersOf(new Map(), packages, 'shop/fee.go')).toEqual([]);
  });
});

describe('the tested modules left out', () => {
  function expected(named: string) {
    const message = `The changed tests sit next to more than 10 files, so weaker tests were not checked in ${named}. Run \`nitpicker --all\` to mutate every file.`;
    return ['tested-modules-capped', 'shop/f0.go', message];
  }

  function cappedFinding(count: number) {
    const project = snapshot([]);
    const capped = Array.from({ length: count }, (_unused, index) => `shop/f${String(index)}.go`);
    writeFileSync(
      path.join(project.reportRoot, 'mutation.json'),
      JSON.stringify({ results: [], weakened: [], capped }),
    );
    const [finding] = readMutationFindings(project);
    return [finding?.rule, finding?.path, finding?.message];
  }

  it('names five of them and counts the rest', () => {
    expect(cappedFinding(7)).toEqual(
      expected('shop/f0.go, shop/f1.go, shop/f2.go, shop/f3.go, shop/f4.go and 2 more'),
    );
  });

  it('names all of a few', () => {
    expect(cappedFinding(2)).toEqual(expected('shop/f0.go, shop/f1.go'));
  });
});

describe('packages of a module', () => {
  it('names a file at the module root without a folder', () => {
    const projectRoot = snapshot([]).projectRoot;
    const spawn = () => ({
      status: 0,
      stdout: `example.com/shop\t${projectRoot}\tmain.go\t\t0\t0\n`,
    });
    const { files } = packagesOf({
      ...createGoContext({ projectRoot, reportRoot: projectRoot, environment: {} }),
      spawn,
    });
    expect([...files.keys()]).toEqual(['main.go']);
  });
});

describe('a go command that prints nothing', () => {
  function silent() {
    const projectRoot = snapshot([]).projectRoot;
    const context = createGoContext({ projectRoot, reportRoot: projectRoot, environment: {} });
    return { ...context, spawn: () => ({ status: 0 }) };
  }

  it('lists no package and no tester', () => {
    expect([...packagesOf(silent()).files]).toEqual([]);
    expect([...testersOf(silent())]).toEqual([]);
  });

  it('records no failing package and no time for the baseline run', () => {
    expect(baselineRun(silent(), { packages: [] })).toEqual({
      failing: new Set(),
      seconds: new Map(),
      profile: undefined,
    });
  });

  it('counts a package event that names no package', () => {
    const context = { ...silent(), spawn: () => ({ status: 0, stdout: '{"Action":"pass"}' }) };
    expect(baselineRun(context, { packages: [] }).seconds).toEqual(new Map([['', 0]]));
  });
});
