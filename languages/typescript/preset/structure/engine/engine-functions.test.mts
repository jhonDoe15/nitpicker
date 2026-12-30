import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { withJavascriptOracle } from '../../../../../shared/engine/notices/javascript-oracle.mts';
import { withEngineNotices } from '../../../../../shared/engine/notices/notice-scope.mts';
import { unitIdOf } from '../../../../../shared/rules/near-duplicates/unit-id.mts';
import { readLayout } from '../../head-policy.mts';
import { useTemporaryProjects } from '../../test-support/temporary-projects.mts';
import { productionFacts, productionFunctions } from '../reuse/project-files.mts';
import { engineFunctions, type ProjectFunctions } from './engine-functions.mts';

const { projectWith } = useTemporaryProjects('nitpicker-engine-functions-');
const hasEngine = findEngine(process.env) !== undefined;

function moduleOf(specifier: string): string {
  return specifier.startsWith('.') ? `module:${path.posix.basename(specifier)}` : specifier;
}

function functionsOf(projectRoot: string, environment: NodeJS.ProcessEnv): ProjectFunctions {
  const facts = productionFacts(projectRoot, {
    layout: readLayout({}),
    moduleOf,
    environment,
    form: 'compact',
  });
  return productionFunctions(facts, { projectRoot, moduleOf, environment });
}

function totalling(name: string, { from, local }: { from: string; local: string }): string {
  return [
    `import { rate as ${local} } from '${from}';`,
    `export function ${name}(rows: number[], floor: number): number {`,
    '  let sum = 0;',
    '  for (const row of rows) {',
    '    if (row > floor) {',
    `      sum += row * ${local}(row) - floor;`,
    '    }',
    '  }',
    '  return sum / rows.length;',
    '}',
    '',
  ].join('\n');
}

const TWO_BRANCHES = [
  "import { left } from './sides';",
  'export function sameEitherWay(side: number): number {',
  '  if (side > 2) {',
  '    return left(side) + 1;',
  '  } else {',
  '    return left(side) + 1;',
  '  }',
  '}',
  '',
].join('\n');

const FILES = {
  'src/a.ts': totalling('total', { from: './rates', local: 'rate' }),
  'src/b.ts': totalling('summed', { from: '../src/rates', local: 'priceOf' }),
  'src/c.ts': totalling('other', { from: './taxes', local: 'rate' }),
  'src/branches.ts': TWO_BRANCHES,
  'src/plain.ts': 'export const plain = (a: number) => a;\n',
};

function pairNames(functions: ProjectFunctions): string[] {
  const sets = functions.nearDuplicates;
  return [...(sets?.originalPairs ?? []), ...(sets?.mixedPairs ?? [])].map((pair) =>
    pair.map(({ unit }) => unit.name).join(' = '),
  );
}

function identified(units: ProjectFunctions['units']) {
  return units.map((unit) => ({ ...unit, id: unitIdOf(unit) }));
}

describe.runIf(hasEngine)('the functions the engine compares', () => {
  it('names an import by the module it resolves to, whatever its local name', () => {
    const functions = functionsOf(projectWith(FILES), process.env);
    const called = functions.units.map(({ name, tree }) => [
      name,
      /module:\w+#rate/u.exec(JSON.stringify(tree))?.[0],
    ]);

    expect(pairNames(functions)).toEqual(['total = summed', 'total = other', 'summed = other']);
    expect(called).toEqual([
      ['total', 'module:rates#rate'],
      ['summed', 'module:rates#rate'],
      ['sameEitherWay', undefined],
      ['other', 'module:taxes#rate'],
    ]);
  });

  it('gives the functions it returns as the Node analyzer gives them', () => {
    const root = projectWith(FILES);
    const { units } = functionsOf(root, process.env);
    const fromNode = withJavascriptOracle(() => functionsOf(root, process.env)).units;
    const names = new Set(units.map(({ name }) => name));

    expect([...names]).toEqual(['total', 'summed', 'sameEitherWay', 'other']);
    expect(identified(units)).toEqual(
      JSON.parse(JSON.stringify(fromNode.filter(({ name }) => names.has(name)))),
    );
  });

  it('compares the functions of a file read here with those of the others', () => {
    const root = projectWith(FILES);
    const fromNode = withJavascriptOracle(() => functionsOf(root, process.env)).units;
    const lines = [
      ...fromNode.filter(({ name }) => name === 'total').map((unit) => ({ unit })),
      {
        path: path.join(root, 'src/b.ts'),
        display: 'src/b.ts',
        names: { priceOf: 'module:rates#rate' },
      },
    ];

    expect(pairNames(engineFunctions(lines, process.env))).toEqual(['total = summed']);
  });

  it('reads a function with very many names', () => {
    const elements = Array.from({ length: 150_000 }, () => 'h').join(', ');
    const root = projectWith({
      'src/wide.ts': `import { h } from './b';\nexport function wide(a: number) {\n  return a > 1 ? [${elements}] : [${elements}];\n}\n`,
    });

    expect(functionsOf(root, process.env).units.map(({ name }) => name)).toEqual(['wide']);
  });
});

describe('the functions without the engine', () => {
  it('says that the checks did not run', async () => {
    const lines = [{ path: '/nowhere/a.ts', display: 'a.ts', names: {} }];
    const { value, runNotes } = await withEngineNotices(() =>
      Promise.resolve(engineFunctions(lines, { NITPICKER_ENGINE: 'off' })),
    );

    expect([value, runNotes.map(({ message }) => message.split(':')[0])]).toEqual([
      { units: [] },
      ['The near-duplicate, duplicate-branch and result-slip checks did not run'],
    ]);
  });
});
