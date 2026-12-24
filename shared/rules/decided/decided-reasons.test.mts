import { describe, expect, it } from 'vitest';
import { decidedConditions } from './decided.mts';
import { decidedConditionFindings } from './decided-conditions.mts';
import {
  binary,
  block,
  call,
  check,
  free,
  functionOf,
  local,
  node,
  NONE,
  num,
} from './test-support/flow-nodes.mts';
import type { FlowNode } from './typed/decided-types.mts';

const KOTLIN = {
  looseBooleans: false,
  unbounded: false,
  kotlin: false,
  references: false,
  go: false,
  remainders: false,
  slipsOnly: false,
} as const;

const x = local('x');
const above = (limit: string) => binary('>', x, num(limit));
const opaque = node('expression', { value: 'spread: x', text: '...x' });
const silent = (test: FlowNode): FlowNode => ({
  kind: test.kind,
  value: String(test.value),
  children: test.children,
  start: 1,
});

function decided(tree: FlowNode): string[] {
  return decidedConditions(tree, KOTLIN).map(
    ({ node: found, verdict, reason }) => `${String(found.text)} ${verdict}: ${reason}`,
  );
}

const arm = (test: FlowNode, start: number) =>
  node('statement', { value: 'case', start }, test, block());
const when = (...arms: FlowNode[]) =>
  functionOf(node('statement', { value: 'when', start: 1 }, NONE, ...arms));
const assertion = node('statement', { value: 'assert', start: 1 }, above('0'));

describe('what earlier arms of a `when` rule out', () => {
  it('names an arm without source text as its condition', () => {
    expect(decided(when(arm(silent(above('0')), 2), arm(above('0'), 3)))).toEqual([
      'x > 0 false: an earlier arm takes `its condition` (line 1)',
    ]);
  });

  it('learns nothing from an arm it cannot read', () => {
    const tested = { ...above('0'), start: 3 };

    expect(decided(when(arm(opaque, 2), arm(tested, 3), arm(above('0'), 4)))).toEqual([
      'x > 0 false: an earlier arm takes `x > 0` (line 3)',
    ]);
  });
});

describe('a condition an assert states', () => {
  it('is reported as true, because assertions may be off', () => {
    expect(decided(functionOf(assertion, check(above('0'), 2)))).toEqual([
      'x > 0 true: the assert on line 1 already states this, and assertions may be off at run time',
    ]);
  });

  it('keeps a guard against what the assert rules out', () => {
    const guard = binary('<=', x, num('0'));

    expect(decided(functionOf(assertion, check(guard, 2)))).toEqual([]);
  });
});

describe('the operands of a chain', () => {
  const chain = (left: FlowNode, right: FlowNode) =>
    functionOf(check(binary('&&', left, right), 1));

  it('names an operand without source text', () => {
    expect(decided(chain(silent(above('1')), above('0')))).toEqual([
      'x > 0 true: `the operand before it` comes first in the same `&&`',
    ]);
  });

  it('learns nothing from an operand it cannot read', () => {
    expect(decided(chain(opaque, above('0')))).toEqual([]);
  });

  it('checks an operand it cannot read only once', () => {
    expect(decided(chain(opaque, binary('&&', opaque, above('0'))))).toEqual([]);
  });
});

describe('the body of a unit', () => {
  it('has no checks without a block', () => {
    expect(decided(node('function', {}, NONE, node('parameters')))).toEqual([]);
  });

  it('checks the statements of a lambda inside a condition', () => {
    const lambda = node('lambda', {}, block(check(above('1'), 3), check(above('1'), 4)));
    const test = call(free('f'), lambda);

    expect(
      decidedConditions(functionOf(check(test, 2)), KOTLIN).map(({ verdict }) => verdict),
    ).toEqual(['false']);
  });

  it('checks a lambda inside a statement once', () => {
    const lambda = node('lambda', {}, block(check(above('1'), 3), check(above('1'), 4)));
    const statement = node('evaluate', {}, call(free('f'), lambda));

    expect(decidedConditions(functionOf(statement), KOTLIN).map(({ verdict }) => verdict)).toEqual([
      'false',
    ]);
  });
});

describe('the finding of a condition without source text', () => {
  it('names the condition by its line', () => {
    const inner = node('if', { start: 2 }, silent(above('0')), block(node('return')), NONE);
    const outer = node('if', { start: 1 }, above('1'), block(inner), NONE);
    const unit = { id: 'f', file: 'app/a.ts', name: 'f()', final: false, tree: functionOf(outer) };
    const context = { analyzerName: 'facts', isExcepted: () => false };

    expect(decidedConditionFindings([unit], context).map(({ identity }) => identity)).toEqual([
      'decided-condition:app/a.ts#f():true:the condition on line 1#1',
    ]);
  });
});
