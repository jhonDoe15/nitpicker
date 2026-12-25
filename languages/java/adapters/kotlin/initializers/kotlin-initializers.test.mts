import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import {
  readKotlinCrapFindings,
  readKotlinStructureFindings,
} from '../test-support/kotlin-metrics-views.mts';
import type { MetricsFunction } from '../test-support/kotlin-metrics-views.mts';
import { fieldAt } from '../../../../../scripts/json/fields.mts';
import { parseFinding as untypedParseFinding } from '../../../../../core/diff/comparison/finding-schema.mts';

const temporaryRoots: string[] = [];
const parseFinding: (value: unknown) => unknown = untypedParseFinding;

afterEach(() => {
  for (const root of temporaryRoots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

const FILE = 'src/main/kotlin/demo/Boot.kt';

const SOURCE = `package demo

class Boot {
    init {
        if (flag()) {
            println("on")
        }
    }

    val table = run {
        if (flag()) 1 else 2
    }

    fun flag() = true
}
`;

function entry(
  name: string,
  start: number,
  end: number,
  extra: Record<string, unknown> = {},
): MetricsFunction {
  return {
    file: FILE,
    name,
    start,
    end,
    lines: end - start + 1,
    statements: 1,
    maxControlNesting: 0,
    parameters: 0,
    complexity: 1,
    inline: false,
    initializer: false,
    lambda: false,
    ...extra,
  };
}

const INIT = entry('Boot.<init>', 4, 8, { initializer: true, complexity: 2 });
const TABLE = entry('Boot.table', 10, 12, { initializer: true, complexity: 2 });
const FILES = [{ file: FILE, package: 'demo', classes: ['demo.Boot'] }];

function sourceLine(number: number, covered: number, missed: number, branches = [0, 0]) {
  return `<line nr="${String(number)}" mi="${String(missed)}" ci="${String(covered)}" mb="${String(branches[0])}" cb="${String(branches[1])}"/>`;
}

function jacoco(sourceLines: string[], methods = '') {
  return `<report name="demo"><package name="demo">
  <class name="demo/Boot" sourcefilename="Boot.kt">
    <method name="&lt;init&gt;" desc="()V" line="3"><counter type="LINE" missed="0" covered="9"/></method>
    ${methods}
  </class>
  <sourcefile name="Boot.kt">${sourceLines.join('')}</sourcefile>
</package></report>`;
}

function bootProject() {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-kotlin-initializers-'));
  temporaryRoots.push(root);
  mkdirSync(path.join(root, 'src/main/kotlin/demo'), { recursive: true });
  writeFileSync(path.join(root, FILE), SOURCE);
  return root;
}

function crap(functions: MetricsFunction[], report: string, crapLimit = 3) {
  const root = bootProject();
  return readKotlinCrapFindings(
    { functions, files: FILES },
    { projectRoot: root, jacoco: report, crapLimit },
  ).map(({ rule, symbol, message }) => `${rule} ${String(symbol)}: ${message}`);
}

const COVERED = [
  sourceLine(4, 1, 0),
  sourceLine(5, 2, 0, [0, 2]),
  sourceLine(6, 1, 0),
  sourceLine(10, 1, 0),
  sourceLine(11, 2, 0, [0, 2]),
];

describe('CRAP of init blocks and property initializers', () => {
  it('passes initializers whose source lines and branches are covered', () => {
    expect(crap([INIT, TABLE], jacoco(COVERED))).toEqual([]);
  });

  it('scores an init block over the coverage of its own lines, whatever method holds them', () => {
    const missed = [
      sourceLine(4, 1, 0),
      sourceLine(5, 0, 2, [2, 0]),
      sourceLine(6, 0, 1),
      sourceLine(10, 1, 0),
      sourceLine(11, 2, 0, [0, 2]),
    ];

    expect(crap([INIT, TABLE], jacoco(missed))).toEqual([
      'crap-score-limit Boot.<init>: Boot.<init> has CRAP 6.00; score must be below 3. Test its uncovered branches, or split a branchy part into its own function. If this is intended, add {"rule":"crap-score-limit","paths":["src/main/kotlin/demo/Boot.kt"],"function":"Boot.<init>","reason":"..."} to "exceptions" in nitpicker.config.json.',
    ]);
  });

  it('scores a property initializer by its untaken branches', () => {
    const untaken = [...COVERED.slice(0, 4), sourceLine(11, 2, 0, [2, 0])];

    expect(crap([INIT, TABLE], jacoco(untaken))).toEqual([
      'crap-score-limit Boot.table: Boot.table has CRAP 6.00; score must be below 3. Test its uncovered branches, or split a branchy part into its own function. If this is intended, add {"rule":"crap-score-limit","paths":["src/main/kotlin/demo/Boot.kt"],"function":"Boot.table","reason":"..."} to "exceptions" in nitpicker.config.json.',
    ]);
  });

  it('reports unknown coverage for an initializer whose lines JaCoCo does not list', () => {
    expect(crap([INIT, TABLE], jacoco([sourceLine(10, 1, 0), sourceLine(11, 2, 0)]))).toEqual([
      'crap-coverage-unknown Boot.<init>: Boot.<init> has unknown coverage and no CRAP score: no test runs it. Add a test that calls it. If this is intended, add {"rule":"crap-coverage-unknown","paths":["src/main/kotlin/demo/Boot.kt"],"function":"Boot.<init>","reason":"..."} to "exceptions" in nitpicker.config.json.',
    ]);
  });

  it('leaves the lines of a unit nested inside an initializer to that unit', () => {
    const inner = entry('Boot.Inner.run', 5, 7, { complexity: 2 });
    const lines = [
      sourceLine(4, 1, 0),
      sourceLine(5, 0, 1),
      sourceLine(6, 0, 1),
      sourceLine(7, 0, 1),
      sourceLine(10, 1, 0),
      sourceLine(11, 2, 0, [0, 2]),
    ];
    const method =
      '<method name="run" desc="()V" line="5"><counter type="LINE" missed="3" covered="0"/></method>';

    expect(crap([INIT, inner, TABLE], jacoco(lines, method))).toEqual([
      'crap-score-limit Boot.Inner.run: Boot.Inner.run has CRAP 6.00; score must be below 3. Test its uncovered branches, or split a branchy part into its own function. If this is intended, add {"rule":"crap-score-limit","paths":["src/main/kotlin/demo/Boot.kt"],"function":"Boot.Inner.run","reason":"..."} to "exceptions" in nitpicker.config.json.',
    ]);
  });

  it('still measures a lambda-valued property through its lambda method', () => {
    const lambda = entry('Boot.handler', 10, 12);
    const method =
      '<method name="handler$lambda$0" desc="()V" line="11"><counter type="LINE" missed="0" covered="2"/></method>';

    expect(crap([lambda], jacoco([], method))).toEqual([]);
  });
});

describe('structure limits of init blocks and property initializers', () => {
  it('measures an init block like a function and names it after its class', () => {
    const root = bootProject();
    const wide = entry('Boot.<init>', 4, 90, { initializer: true, statements: 25 });

    const findings = readKotlinStructureFindings({ functions: [wide], files: FILES }, root);

    expect(findings.map(({ rule, symbol, message }) => ({ rule, symbol, message }))).toEqual([
      {
        rule: 'function-lines-limit',
        symbol: 'Boot.<init>',
        message:
          'Boot.<init> has 87 lines; limit is 50. If this is intended, add {"rule":"function-lines-limit","paths":["src/main/kotlin/demo/Boot.kt"],"function":"Boot.<init>","reason":"..."} to "exceptions" in nitpicker.config.json.',
      },
      {
        rule: 'function-statements-limit',
        symbol: 'Boot.<init>',
        message:
          'Boot.<init> has 25 statements; limit is 15. Split by responsibility and name each part for what it checks or does. If this is intended, add {"rule":"function-statements-limit","paths":["src/main/kotlin/demo/Boot.kt"],"function":"Boot.<init>","reason":"..."} to "exceptions" in nitpicker.config.json.',
      },
    ]);
  });
});

describe('identity of init blocks', () => {
  const NESTED = { initializer: true, maxControlNesting: 3, complexity: 4 };

  function structure(functions: MetricsFunction[]) {
    const root = bootProject();
    return readKotlinStructureFindings({ functions, files: FILES }, root).map(
      ({ rule, identity, ratchet }) => [
        rule,
        identity.replace(/source:\w+$/, 'source:H'),
        ratchet?.key,
      ],
    );
  }

  it('keeps the identity of a legacy init block when blocks that are under the limit come, go or move around it', () => {
    const legacy = entry('Boot.<init>', 4, 8, NESTED);
    const alone = structure([legacy]);

    expect(alone).toEqual([
      [
        'function-control-nesting-limit',
        'function:Boot.<init>:occurrence:1:source:H',
        'function:Boot.<init>:occurrence:1:maxControlNesting',
      ],
    ]);
    expect(structure([entry('Boot.<init>', 1, 2, { initializer: true }), legacy])).toEqual(alone);
    expect(structure([legacy, entry('Boot.<init>', 10, 12, { initializer: true })])).toEqual(alone);
  });

  it('reports the nesting of an init block or a property initializer without advice to return early', () => {
    const root = bootProject();
    const functions = [
      entry('Boot.<init>', 4, 8, NESTED),
      entry('Boot.table', 10, 12, NESTED),
      entry('Boot.flag', 14, 14, { maxControlNesting: 3 }),
    ];

    const findings = readKotlinStructureFindings({ functions, files: FILES }, root);

    expect(
      findings.map(({ symbol, allowedForm, message }) => [
        symbol,
        allowedForm,
        allowedForm !== undefined && message.includes(allowedForm),
        fieldAt(
          parseFinding(findings.find((finding) => finding.symbol === symbol)),
          'exception',
          'function',
        ),
      ]),
    ).toEqual([
      ['Boot.<init>', 'Move the nested part into its own function.', true, 'Boot.<init>'],
      ['Boot.table', 'Move the nested part into its own function.', true, 'Boot.table'],
      [
        'Boot.flag',
        'Return early instead of nesting; where the deepest level already does, move the inner loop or callback into a named function, or flatten the lists first.',
        true,
        'Boot.flag',
      ],
    ]);
    expect(findings.map(({ symbol, message }) => [symbol, message])).toEqual([
      [
        'Boot.<init>',
        'Boot.<init> nests control flow 3 deep (limit 2). Move the nested part into its own function. If this is intended, add {"rule":"function-control-nesting-limit","paths":["src/main/kotlin/demo/Boot.kt"],"function":"Boot.<init>","reason":"..."} to "exceptions" in nitpicker.config.json.',
      ],
      [
        'Boot.table',
        'Boot.table nests control flow 3 deep (limit 2). Move the nested part into its own function. If this is intended, add {"rule":"function-control-nesting-limit","paths":["src/main/kotlin/demo/Boot.kt"],"function":"Boot.table","reason":"..."} to "exceptions" in nitpicker.config.json.',
      ],
      [
        'Boot.flag',
        'Boot.flag nests control flow 3 deep (limit 2). Return early instead of nesting; where the deepest level already does, move the inner loop or callback into a named function, or flatten the lists first. If this is intended, add {"rule":"function-control-nesting-limit","paths":["src/main/kotlin/demo/Boot.kt"],"function":"Boot.flag","reason":"..."} to "exceptions" in nitpicker.config.json.',
      ],
    ]);
  });
});

describe('CRAP identity of init blocks', () => {
  function identities(functions: MetricsFunction[], lines: string[]) {
    const root = bootProject();
    return readKotlinCrapFindings(
      { functions, files: FILES },
      { projectRoot: root, jacoco: jacoco(lines), crapLimit: 3 },
    ).map(({ identity }) => identity.replace(/source:\w+$/, 'source:H'));
  }

  const MISSED = [sourceLine(4, 0, 1), sourceLine(5, 0, 2, [2, 0]), sourceLine(6, 0, 1)];

  it('keeps the identity of an init block over the limit when another init block comes before it', () => {
    const legacy = entry('Boot.<init>', 4, 8, { initializer: true, complexity: 2 });
    const before = entry('Boot.<init>', 1, 2, { initializer: true, complexity: 1 });
    const lines = [...MISSED, sourceLine(1, 1, 0)];

    expect(identities([legacy], lines)).toEqual(['function:Boot.<init>:source:H']);
    expect(identities([before, legacy], lines)).toEqual(identities([legacy], lines));
  });

  it('numbers init blocks over the limit only among those with the same source', () => {
    const legacy = entry('Boot.<init>', 4, 8, { initializer: true, complexity: 2 });
    const above = entry('Boot.<init>', 1, 2, { initializer: true, complexity: 2 });
    const lines = [...MISSED, sourceLine(1, 0, 1), sourceLine(2, 0, 2, [2, 0])];

    expect(identities([above, legacy], lines)).toEqual([
      'function:Boot.<init>:source:H',
      'function:Boot.<init>:source:H',
    ]);
  });
});
