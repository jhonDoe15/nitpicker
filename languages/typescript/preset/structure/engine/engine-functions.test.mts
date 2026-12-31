import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { useTemporaryProjects } from '../../test-support/temporary-projects.mts';
import { engineAnswers } from '../../../../../shared/engine/model/engine-answers.mts';
import { functionsIn, functionsQuestion, type ProjectFunctions } from './engine-functions.mts';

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

function functionsOf(
  files: Readonly<Record<string, string>>,
  excepted: readonly string[] = [],
): ProjectFunctions {
  const request = { projectRoot: projectWith(files), files: Object.keys(files) };
  const question = functionsQuestion(request, excepted);
  const [answer] = engineAnswers([question], process.env);
  return functionsIn(answer?.value);
}

describe.runIf(hasEngine)('the functions the engine compares', () => {
  it('reports the copies and hands back only the functions judged alone', () => {
    const { units, reported } = functionsOf(FILES);

    expect(units.map(({ name }) => name)).toEqual(['sameEitherWay']);
    expect(reported.map(({ symbol, values }) => [symbol, values['difference']])).toEqual([
      ['other', expect.stringContaining('value')],
    ]);
  });

  it('names no function of an excepted file', () => {
    expect(functionsOf(FILES, ['src/a.ts', 'src/b.ts']).reported).toEqual([]);
  });

  it('reads a function with very many names', () => {
    const elements = Array.from({ length: 150_000 }, () => 'h').join(', ');
    const functions = functionsOf({
      'src/wide.ts': `import { h } from './b';\nexport function wide(a: number) {\n  return a > 1 ? [${elements}] : [${elements}];\n}\n`,
    });

    expect(functions.units.map(({ name }) => name)).toEqual(['wide']);
  });
});
