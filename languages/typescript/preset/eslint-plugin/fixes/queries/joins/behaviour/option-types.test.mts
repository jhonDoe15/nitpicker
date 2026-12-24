import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { typeServices } from '../../../../rules/security/security-values.mts';
import { mikroStrategyFix } from '../mikro-strategy.mts';
import { isEagerType, optionAccepts } from '../option-types.mts';
import { argumentOf, callOf, fixedBy, probed } from '../../../support/test-support/probe.mts';
import type { ProbeSource } from '../../../support/test-support/probe.mts';
import { joinProject } from '../test-support/join-project.mts';

const source = joinProject();
const TYPED = "export {};\ndeclare function find(o: { strategy?: 'select-in' }): void;\nfind({});";
const ACCEPTED = { key: 'strategy', literal: 'select-in' };

function accepts(given: ProbeSource, older = false): boolean[] {
  return probed(given, 'CallExpression', (node, context) => {
    const options = argumentOf(node, 0);
    const checker = typeServices(context)?.program.getTypeChecker();
    if (older && checker !== undefined) {
      Object.defineProperty(checker, 'isTypeAssignableTo', { value: undefined });
    }
    return (
      options.type === AST_NODE_TYPES.ObjectExpression && optionAccepts(context, options, ACCEPTED)
    );
  });
}

describe('optionAccepts', () => {
  it('asks the declared type of the options', () => {
    expect(accepts(source(TYPED))).toStrictEqual([true]);
  });

  it('refuses options that no type describes', () => {
    expect(accepts(source('export {};\ndeclare const find: any;\nfind({});'))).toStrictEqual([
      false,
    ]);
  });

  it('refuses without type information', () => {
    expect(accepts({ code: 'find({});' })).toStrictEqual([false]);
  });

  it('trusts the property on a checker that cannot compare types', () => {
    const older = joinProject();
    expect(accepts(older(TYPED), true)).toStrictEqual([true]);
  });
});

describe('mikroStrategyFix without type information', () => {
  it('cannot tell that a filter variable holds a key', () => {
    expect(
      fixedBy("find(filter, { populate: ['a'] });", 'CallExpression', (node, context) => {
        const call = callOf(node);
        return mikroStrategyFix(context, {
          call,
          join: { orm: 'mikroOrm', node: argumentOf(node, 1), joined: new Map([['a', true]]) },
        });
      }),
    ).toBeUndefined();
  });
});

describe('isEagerType', () => {
  it('knows nothing eager about a type without a declaration', () => {
    const eager = probed(source('export const id = 1;'), 'Literal', (node, context) =>
      isEagerType(typeServices(context)?.getTypeAtLocation(node)),
    );
    expect(eager).toStrictEqual([false]);
  });
});
