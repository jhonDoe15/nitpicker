import { describe, expect, it } from 'vitest';
import { ormProject } from '../../../../test-support/projects/orm-project.mts';
import { loopCall } from '../loop-call.mts';
import { callOf, probed } from '../../../support/test-support/probe.mts';

const project = ormProject('loop-call-shapes');
const MAP = 'ids.map(async (id) => { await load(id); })';

function shape(code: string): string | undefined {
  const source = project.typed(`export {};\ndeclare const ids: string[];\n${code}`);
  const [found] = probed(
    { ...source, root: project.root },
    'CallExpression[callee.name="load"]',
    (node, context) => {
      const loop = loopCall(context, callOf(node));
      return loop === undefined ? undefined : loop.hoistBefore.type;
    },
  );
  return found;
}

describe('loopCall', () => {
  it.each([
    [`await ${MAP};`, 'ExpressionStatement'],
    [`const all = await Promise.all(${MAP});`, 'VariableDeclaration'],
    [`export async function run() { return Promise.all(${MAP}); }`, 'ReturnStatement'],
  ])('hoists before the statement that holds %s', (code, holder) => {
    expect(shape(code)).toStrictEqual(holder);
  });

  it.each([
    `export function run() { ${MAP}; }`,
    `const all = await Promise.all(${MAP}), other = 1;`,
    `use(${MAP});`,
    'let a = ""; for (a of ids) { await load(a); }',
    `ids.map(async ({ length }) => { await load(length); });`,
    `ids['map'](async (id) => { await load(id); });`,
    `ids.filter(async (id) => { await load(id); });`,
    `for (const id of ids) ;\nfor (var a of ids) { await load(a); a = ''; }`,
  ])('declines %s', (code) => {
    expect(shape(code)).toBeUndefined();
  });
});
