import { describe, expect, it } from 'vitest';
import { exceptionHint } from '../../../../shared/rules/exceptions.mts';
import { goFactFindings } from './go-fact-findings.mts';
import { goFacts } from './go-facts.mts';
import { reportDefinition, reportFile, reportUsage } from '../test-support/go-report-fixtures.mts';
import type { FindingRow } from '../go-types.mts';

const file = reportFile;
const usage = reportUsage;
const definition = reportDefinition;

const STORE = 'example.com/shop/internal/store';

const REPORT = {
  files: [
    file('cmd/app/main.go', { package: 'main' }),
    file('internal/store/store.go'),
    file('internal/store/helper.go'),
    file('internal/store/store_test.go'),
    file('internal/store/export_test.go', { package: 'store_test' }),
  ],
  definitions: [
    definition('cmd/app/main.go', 'main', { entry: true }),
    definition('internal/store/store.go', 'New'),
    definition('internal/store/store.go', 'Item', { kind: 'type' }),
    definition('internal/store/helper.go', 'OnlyTests'),
    definition('internal/store/helper.go', 'Fixture'),
    definition('internal/store/helper.go', 'helper'),
  ],
  usages: [
    usage('cmd/app/main.go', {
      imports: [{ path: STORE, name: 'shop', line: 4 }],
      names: ['shop'],
      selectors: [{ qualifier: 'shop', name: 'New' }],
    }),
    usage('internal/store/store.go', { names: ['helper'], local: ['Item'] }),
    usage('internal/store/helper.go'),
    usage('internal/store/store_test.go', { names: ['OnlyTests', 'helper'] }),
    usage('internal/store/export_test.go', {
      imports: [{ path: STORE, name: '', line: 3 }],
      names: ['Fixture'],
      selectors: [{ qualifier: 'store', name: 'Fixture' }],
    }),
  ],
};

function rows(findings: readonly FindingRow[]) {
  return findings.map(({ rule, path, symbol }) => `${rule} ${path} ${String(symbol)}`);
}

describe('Go facts', () => {
  it('links names used across files of a package, selectors into module packages and same-file uses', () => {
    expect(goFacts(REPORT, { module: 'example.com/shop' }).imports).toEqual([
      {
        from: 'cmd/app/main.go',
        to: 'internal/store/store.go',
        names: [{ name: 'New' }],
        role: 'production',
      },
      {
        from: 'internal/store/store.go',
        to: 'internal/store/helper.go',
        names: [{ name: 'helper' }],
        role: 'production',
      },
      {
        from: 'internal/store/store.go',
        to: 'internal/store/store.go',
        names: [{ name: 'Item' }],
        role: 'production',
      },
      {
        from: 'internal/store/store_test.go',
        to: 'internal/store/helper.go',
        names: [{ name: 'helper' }, { name: 'OnlyTests' }],
        role: 'test',
      },
      {
        from: 'internal/store/export_test.go',
        to: 'internal/store/helper.go',
        names: [{ name: 'Fixture' }],
        role: 'test',
      },
    ]);
  });

  it('reports exported names only tests use, in packages other modules cannot import', () => {
    const facts = goFacts(REPORT, { module: 'example.com/shop' });
    expect(rows(goFactFindings(facts))).toEqual([
      'test-only-export internal/store/helper.go Fixture',
      'test-only-export internal/store/helper.go OnlyTests',
    ]);
  });

  it('counts the exported API of an importable package as used', () => {
    const report = {
      ...REPORT,
      files: REPORT.files.map((entry) => ({ ...entry, path: entry.path.replace('internal/', '') })),
      definitions: REPORT.definitions.map((entry) => ({
        ...entry,
        file: entry.file.replace('internal/', ''),
      })),
      usages: REPORT.usages.map((entry) => ({
        ...entry,
        file: entry.file.replace('internal/', ''),
        imports: entry.imports.map((spec) => ({
          ...spec,
          path: spec.path.replace('internal/', ''),
        })),
      })),
    };
    const facts = goFacts(report, { module: 'example.com/shop' });
    expect(facts.packages).toEqual([
      { root: 'cmd/app', published: false },
      { root: 'store', published: true },
    ]);
    expect(goFactFindings(facts)).toEqual([]);
  });

  it('judges every package of a module other modules cannot fetch', () => {
    const facts = goFacts(REPORT, { module: 'shop' });
    expect(facts.packages.map(({ published }) => published)).toEqual([false, false]);
  });

  it('links a blank or method-only import to every file of the package, and resolves dot imports', () => {
    const report = {
      files: [
        file('app/main.go', { package: 'main' }),
        file('app/dot.go', { package: 'main' }),
        file('features/cart/cart.go'),
        file('shared/money/money.go'),
        file('shared/money/round.go'),
      ],
      definitions: [definition('shared/money/round.go', 'Round')],
      usages: [
        usage('app/main.go', { imports: [{ path: 'shop/shared/money', name: '_', line: 3 }] }),
        usage('app/dot.go', {
          imports: [{ path: 'shop/shared/money', name: '.', line: 3 }],
          names: ['Round'],
        }),
        usage('features/cart/cart.go', {
          imports: [{ path: 'shop/shared/money', name: '', line: 3 }],
          names: ['money'],
          selectors: [{ qualifier: 'money', name: 'Round' }],
        }),
        usage('shared/money/money.go'),
        usage('shared/money/round.go'),
      ],
    };
    const facts = goFacts(report, { module: 'shop' });
    expect(facts.imports.map(({ from, to, names }) => [from, to, names.length])).toEqual([
      ['app/main.go', 'shared/money/money.go', 0],
      ['app/main.go', 'shared/money/round.go', 0],
      ['app/dot.go', 'shared/money/round.go', 1],
      ['features/cart/cart.go', 'shared/money/round.go', 1],
    ]);
  });

  it('reports shared code that one feature alone uses', () => {
    const report = {
      files: [file('features/cart/cart.go'), file('shared/money/round.go')],
      definitions: [definition('shared/money/round.go', 'Round')],
      usages: [
        usage('features/cart/cart.go', {
          imports: [{ path: 'shop/shared/money', name: '', line: 3 }],
          names: ['money'],
          selectors: [{ qualifier: 'money', name: 'Round' }],
        }),
        usage('shared/money/round.go'),
      ],
    };
    const findings = goFactFindings(goFacts(report, { module: 'shop' }));
    expect(findings.map(({ rule, path }) => `${rule} ${path}`)).toEqual([
      'shared-used-by-one-feature shared/money/round.go',
    ]);
    expect(
      goFactFindings(goFacts(report, { module: 'shop' }), {
        policy: { layout: { sharedRoots: ['lib'] } },
      }),
    ).toEqual([]);
  });

  it('reports feature internals, shared code using a feature and a cycle of features', () => {
    const report = {
      files: [
        file('features/cart/cart.go'),
        file('features/billing/billing.go'),
        file('features/billing/store/store.go'),
        file('shared/money/round.go'),
      ],
      definitions: [
        definition('features/cart/cart.go', 'Add'),
        definition('features/billing/billing.go', 'Charge'),
        definition('features/billing/store/store.go', 'Save'),
        definition('shared/money/round.go', 'Round'),
      ],
      usages: [
        usage('features/cart/cart.go', {
          imports: [
            { path: 'shop/features/billing', name: '', line: 3 },
            { path: 'shop/features/billing/store', name: '', line: 4 },
          ],
          names: ['billing', 'store'],
          selectors: [
            { qualifier: 'billing', name: 'Charge' },
            { qualifier: 'store', name: 'Save' },
          ],
        }),
        usage('features/billing/billing.go', {
          imports: [{ path: 'shop/features/cart', name: '', line: 3 }],
          names: ['cart'],
          selectors: [{ qualifier: 'cart', name: 'Add' }],
        }),
        usage('features/billing/store/store.go'),
        usage('shared/money/round.go', {
          imports: [{ path: 'shop/features/billing', name: '', line: 3 }],
          names: ['billing'],
          selectors: [{ qualifier: 'billing', name: 'Charge' }],
        }),
      ],
    };

    const findings = goFactFindings(goFacts(report, { module: 'shop' }));

    expect(findings.map(({ rule, path }) => `${rule} ${path}`).sort()).toEqual([
      'feature-cycle features/billing/billing.go',
      'feature-cycle features/cart/cart.go',
      'feature-internal-import features/cart/cart.go',
      'shared-imports-feature shared/money/round.go',
    ]);
    expect(findings.find(({ rule }) => rule === 'feature-internal-import')?.message).toBe(
      `Import feature billing only through the package directly in features/billing/: features/cart/cart.go imports its internal module features/billing/store/store.go. Expose what it needs there, or move the code both use to a shared root. ${exceptionHint('feature-internal-import', 'features/cart/cart.go')}`,
    );
  });

  it('reports doc comments that restate their name and new console output of tests', () => {
    const report = {
      files: [file('cart/cart.go'), file('cart/cart_test.go')],
      definitions: [definition('cart/cart.go', 'Close')],
      usages: [usage('cart/cart.go'), usage('cart/cart_test.go')],
      tests: [{ file: 'cart/cart_test.go', name: 'TestClose' }],
      docComments: [
        {
          file: 'cart/cart.go',
          line: 2,
          name: 'Close',
          qualifier: 'Cart.Close',
          lines: ['Close closes.'],
        },
        { file: 'cart/cart.go', line: 8, name: 'Open', lines: ['Open closes.'], detailed: true },
      ],
    };
    const testRun = {
      outputs: [
        { package: 'shop/cart', test: 'TestClose', output: '2026/11/10 10:00:00 pool leaked\n' },
      ],
    };
    const findings = goFactFindings(goFacts(report, { module: 'shop', testRun }), {
      policy: { testConsole: { allow: [{ contains: 'other' }] } },
    });
    expect(
      findings.map(({ tool, rule, path, symbol }) => `${tool} ${rule} ${path} ${String(symbol)}`),
    ).toEqual([
      'facts doc-comment-content cart/cart.go Close',
      'test-runtime test-console-output cart/cart_test.go undefined',
    ]);
    const allowed = goFactFindings(goFacts(report, { module: 'shop', testRun }), {
      policy: { testConsole: { allow: [{ contains: 'pool leaked' }] } },
    });
    expect(allowed.map(({ rule }) => rule)).toEqual(['doc-comment-content']);
  });

  it('gives a type doc comment 20 lines and another one 10', () => {
    const lines = (count: number) =>
      Array.from({ length: count }, (_, at) => `Line ${String(at)}.`);
    const comment = (name: string, count: number, kind?: 'type') => ({
      file: 'cart/cart.go',
      line: 2,
      name,
      lines: lines(count),
      ...(kind === undefined ? {} : { kind }),
    });
    const report = {
      files: [file('cart/cart.go')],
      definitions: [],
      usages: [],
      tests: [],
      docComments: [
        comment('Cart', 20, 'type'),
        comment('Store', 21, 'type'),
        comment('Total', 11),
      ],
    };

    const findings = goFactFindings(goFacts(report, { module: 'shop' }));

    expect(findings.map(({ symbol }) => symbol)).toEqual(['Store', 'Total']);
  });
});
