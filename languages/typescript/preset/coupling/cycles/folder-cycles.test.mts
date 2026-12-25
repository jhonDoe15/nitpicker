import { describe, expect, it } from 'vitest';
import { evaluateCoupling } from '../evaluate-coupling.mts';
import { analyzeCoupling } from '../test-support/analyze-view.mts';

const ROOT = 'src/main';

type Import = readonly [from: string, to: string, kind?: 'type-only'];

function graphOf(imports: readonly Import[]) {
  const files = [...new Set(imports.flatMap(([from, to]) => [from, to]))];
  return {
    modules: files.map((file) => ({
      source: `${ROOT}/${file}`,
      dependencies: imports
        .filter(([from]) => from === file)
        .map(([, to, kind]) => ({
          resolved: `${ROOT}/${to}`,
          dependencyTypes: [kind ?? 'local'],
        })),
    })),
  };
}

function cyclesOf(imports: readonly Import[], exceptions: readonly unknown[] = []) {
  const report = analyzeCoupling(graphOf(imports), ROOT);
  const findings = evaluateCoupling(
    { ...report, modules: report.modules.map(({ source }) => ({ file: source })) },
    'coupling',
    { exceptions },
  );
  return findings
    .filter(({ rule }) => rule === 'package-cycle')
    .map(({ path, identity }) => `${path} ${identity}`);
}

describe('folder cycles', () => {
  it.each<[string, Import[], string[]]>([
    [
      'reports each folder of a cycle between folders that no module cycle explains',
      [
        ['orders/a.ts', 'billing/b.ts'],
        ['billing/c.ts', 'orders/d.ts'],
      ],
      [`${ROOT}/billing/b.ts cycle:${ROOT}/billing`, `${ROOT}/orders/a.ts cycle:${ROOT}/orders`],
    ],
    [
      'reports a module cycle between two folders once for the folders, as the module rule does for the modules',
      [
        ['orders/a.ts', 'billing/b.ts'],
        ['billing/b.ts', 'orders/a.ts'],
      ],
      [`${ROOT}/billing/b.ts cycle:${ROOT}/billing`, `${ROOT}/orders/a.ts cycle:${ROOT}/orders`],
    ],
    [
      'reports two features that depend on each other when no module cycle shows it',
      [
        ['features/orders/a.ts', 'features/billing/b.ts'],
        ['features/billing/c.ts', 'features/orders/d.ts'],
      ],
      [
        `${ROOT}/features/billing/b.ts cycle:${ROOT}/features/billing`,
        `${ROOT}/features/orders/a.ts cycle:${ROOT}/features/orders`,
      ],
    ],
  ])('%s', (_name, imports, expected) => {
    expect(cyclesOf(imports)).toEqual(expected);
  });

  it('names the other folders of the cycle and the exception route in the message', () => {
    const report = analyzeCoupling(
      graphOf([
        ['orders/a.ts', 'billing/b.ts'],
        ['billing/c.ts', 'orders/d.ts'],
      ]),
      ROOT,
    );
    const [first] = evaluateCoupling(
      { ...report, modules: report.modules.map(({ source }) => ({ file: source })) },
      'coupling',
    ).filter(({ rule }) => rule === 'package-cycle');

    expect(first?.message).toBe(
      `Folder ${ROOT}/billing is in a dependency cycle with ${ROOT}/orders. ` +
        'Move the shared types down into one of them, or invert one dependency behind an interface. ' +
        `If this is intended, add {"rule":"package-cycle","paths":["${ROOT}/billing/b.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.`,
    );
  });

  it('does not report a back edge that is only a type import', () => {
    expect(
      cyclesOf([
        ['orders/a.ts', 'billing/b.ts'],
        ['billing/c.ts', 'orders/d.ts', 'type-only'],
      ]),
    ).toEqual([]);
  });

  it('does not report folders that depend in one direction', () => {
    expect(
      cyclesOf([
        ['orders/a.ts', 'billing/b.ts'],
        ['billing/b.ts', 'shared/c.ts'],
      ]),
    ).toEqual([]);
  });

  it('leaves a cycle between features to feature-cycle, and reports one that a feature cycle does not explain', () => {
    const features = 'features';
    const explained = cyclesOf([
      [`${features}/orders/index.ts`, `${features}/billing/index.ts`],
      [`${features}/billing/index.ts`, `${features}/orders/index.ts`],
    ]);
    const unexplained = cyclesOf([
      [`${features}/orders/ui/panel.ts`, `${features}/orders/model/order.ts`],
      [`${features}/orders/model/order.ts`, `${features}/orders/ui/panel.ts`],
    ]);

    expect(explained).toEqual([]);
    expect(unexplained).toHaveLength(2);
  });

  it('reports a ring of three features, also through their sub-folders', () => {
    expect(
      cyclesOf([
        ['features/orders/ui/page.ts', 'features/billing/model/invoice.ts'],
        ['features/billing/model/total.ts', 'features/customers/model/customer.ts'],
        ['features/customers/model/debt.ts', 'features/orders/ui/labels.ts'],
      ]),
    ).toEqual([
      `${ROOT}/features/billing/model/invoice.ts cycle:${ROOT}/features/billing/model`,
      `${ROOT}/features/customers/model/customer.ts cycle:${ROOT}/features/customers/model`,
      `${ROOT}/features/orders/ui/labels.ts cycle:${ROOT}/features/orders/ui`,
    ]);
  });

  it('reports features whose folder cycle stays after their module cycle is gone', () => {
    expect(
      cyclesOf([
        ['features/orders/index.ts', 'features/billing/index.ts'],
        ['features/billing/index.ts', 'features/orders/index.ts'],
        ['features/orders/a.ts', 'features/billing/b.ts'],
        ['features/billing/c.ts', 'features/orders/d.ts'],
      ]),
    ).toHaveLength(2);
  });

  it('does not report features that depend on each other one way or only for a type', () => {
    expect(
      cyclesOf([
        ['features/orders/a.ts', 'features/billing/b.ts'],
        ['features/orders/c.ts', 'features/billing/d.ts'],
        ['features/billing/e.ts', 'features/orders/f.ts', 'type-only'],
      ]),
    ).toEqual([]);
  });

  it('does not repeat a cycle between features that the module rule reports through their entry points', () => {
    expect(
      cyclesOf([
        ['features/orders/index.ts', 'features/orders/debt.ts'],
        ['features/orders/debt.ts', 'features/billing/index.ts'],
        ['features/billing/index.ts', 'features/billing/total.ts'],
        ['features/billing/total.ts', 'features/orders/index.ts'],
      ]),
    ).toEqual([]);
  });

  it('does not report features whose way back is only a story or a mock', () => {
    expect(
      cyclesOf([
        ['features/orders/a.ts', 'features/billing/b.ts'],
        ['features/billing/card.stories.tsx', 'features/orders/d.ts'],
        ['features/billing/__mocks__/total.ts', 'features/orders/d.ts'],
      ]),
    ).toEqual([]);
  });

  it.each([
    ['auth', 'index.ts', 'login/form.ts', 'types.ts'],
    ['pages', 'index.ts', 'home/home.ts', 'layout.ts'],
  ])('does not report %s, a folder and its own subfolder', (folder, barrel, child, parent) => {
    expect(
      cyclesOf([
        [`${folder}/${barrel}`, `${folder}/${child}`],
        [`${folder}/${child}`, `${folder}/${parent}`],
      ]),
    ).toEqual([]);
  });

  it('honours an exception on the path of the folder', () => {
    const imports: Import[] = [
      ['orders/a.ts', 'billing/b.ts'],
      ['billing/c.ts', 'orders/d.ts'],
    ];

    expect(
      cyclesOf(imports, [
        { rule: 'package-cycle', paths: [`${ROOT}/billing/**`], reason: 'legacy' },
      ]),
    ).toEqual([`${ROOT}/orders/a.ts cycle:${ROOT}/orders`]);
  });
});
