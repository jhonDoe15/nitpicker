import { describe, expect, it } from 'vitest';
import { appendingArgument, memberCallee, removingLastArgument } from '../calls.mts';
import { argumentOf, callOf, fixedBy, probed } from '../test-support/probe.mts';

const TARGET = 'CallExpression[callee.name="run"]';

describe('appendingArgument', () => {
  it.each([
    ['run();', 'run(x);'],
    ['run(a);', 'run(a, x);'],
  ])('appends to %s', (code, output) => {
    expect(
      fixedBy(code, TARGET, (node, context) =>
        appendingArgument(context.sourceCode, callOf(node), 'x'),
      ),
    ).toStrictEqual(output);
  });
});

function removedArgument(code: string, index: number): string | undefined {
  return fixedBy(code, TARGET, (node, context) =>
    removingLastArgument(context.sourceCode, callOf(node), argumentOf(node, index)),
  );
}

describe('removingLastArgument', () => {
  it.each([
    ['run(a);', 0, 'run();'],
    ['run(a, b);', 1, 'run(a);'],
  ])('removes the last argument of %s', (code, index, output) => {
    expect(removedArgument(code, index)).toStrictEqual(output);
  });

  it.each([
    ['an argument before the last one', 'run(a, b);', 0],
    ['a comment between the arguments', 'run(a, /* why */ b);', 1],
  ])('leaves %s alone', (_name, code, index) => {
    expect(removedArgument(code, index)).toBeUndefined();
  });
});

describe('memberCallee', () => {
  it.each([
    ['a.run();', ['MemberExpression']],
    ['a["run"]();', [undefined]],
    ['run();', [undefined]],
  ])('returns the member %s calls', (code, types) => {
    expect(
      probed(code, 'CallExpression', (node) => memberCallee(callOf(node))?.type),
    ).toStrictEqual(types);
  });
});
