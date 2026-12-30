import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { withEngineNotices } from '../../../../../shared/engine/notices/notice-scope.mts';
import { useTemporaryProjects } from '../../test-support/temporary-projects.mts';
import { engineFunctions, type ProjectFunctions } from './engine-functions.mts';

const { projectWith } = useTemporaryProjects('nitpicker-engine-functions-');
const hasEngine = findEngine(process.env) !== undefined;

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

function functionsOf(files: Readonly<Record<string, string>>): ProjectFunctions {
  return engineFunctions(Object.keys(files), {
    projectRoot: projectWith(files),
    environment: process.env,
  });
}

describe.runIf(hasEngine)('the functions the engine compares', () => {
  it('names an import by the module it resolves to, whatever its local name', () => {
    const functions = functionsOf(FILES);
    const called = functions.units.map(({ name, tree }) => [
      name,
      /(?:path|file):[\w/.]+#rate/u.exec(JSON.stringify(tree))?.[0],
    ]);

    expect(pairNames(functions)).toEqual(['total = summed', 'total = other', 'summed = other']);
    expect(called).toEqual([
      ['total', 'path:src/rates#rate'],
      ['summed', 'path:src/rates#rate'],
      ['other', 'path:src/taxes#rate'],
      ['sameEitherWay', undefined],
    ]);
  });

  it('reads a function with very many names', () => {
    const elements = Array.from({ length: 150_000 }, () => 'h').join(', ');
    const functions = functionsOf({
      'src/wide.ts': `import { h } from './b';\nexport function wide(a: number) {\n  return a > 1 ? [${elements}] : [${elements}];\n}\n`,
    });

    expect(functions.units.map(({ name }) => name)).toEqual(['wide']);
  });
});

describe('the functions without the engine', () => {
  it('says that the checks did not run', async () => {
    const { value, runNotes } = await withEngineNotices(() =>
      Promise.resolve(
        engineFunctions(['a.ts'], {
          projectRoot: '/nowhere',
          environment: { NITPICKER_ENGINE: 'off' },
        }),
      ),
    );

    expect([value, runNotes.map(({ message }) => message.split(':')[0])]).toEqual([
      { units: [] },
      ['The near-duplicate, duplicate-branch and result-slip checks did not run'],
    ]);
  });
});
