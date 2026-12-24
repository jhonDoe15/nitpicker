import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import { typeServices } from '../../../../rules/security/security-values.mts';
import { isInvariant } from '../../loops/invariants.mts';
import { keyColumn } from '../../orm/key-column.mts';
import { isModernTypeorm } from '../../orm/project-files.mts';
import { isSelfReferencing, primaryProperty } from '../../orm/typeorm-columns.mts';
import { hasPerRowEffects } from '../../orm/typeorm-hooks.mts';
import { hasUniqueKeys } from '../../loops/unique-keys.mts';
import { spliced } from '../text.mts';
import { isItemChain, keyedWhere, scalarOf } from '../lookups/lookup-plan.mts';
import type { WriteSite } from './write-loop.mts';

export type TypeormWrite = {
  readonly keyExpression: TSESTree.Expression;
  readonly callText: (part: string) => string;
};

const ARGUMENT_COUNTS = new Map([
  ['delete', 1],
  ['update', 2],
]);

type Keyed = {
  readonly keyName: string;
  readonly keyExpression: TSESTree.Expression;
  readonly replace: (part: string) => { range: TSESTree.Range; text: string };
};

type Target = {
  readonly checker: TypeScript.TypeChecker;
  readonly entity: TypeScript.Type;
};

function primaryKeyed(
  { checker, entity }: Target,
  argument: TSESTree.Expression,
): Keyed | undefined {
  const keyName = primaryProperty(checker, entity);
  if (keyName === undefined) {
    return undefined;
  }
  return {
    keyName,
    keyExpression: argument,
    replace: (part) => ({ range: argument.range, text: `{ ${keyName}: In(${part}) }` }),
  };
}

function whereKeyed(site: WriteSite, argument: TSESTree.ObjectExpression): Keyed | undefined {
  const keyed = keyedWhere(site, argument);
  if (keyed === undefined) {
    return undefined;
  }
  return {
    keyName: keyed.keyName,
    keyExpression: keyed.keyExpression,
    replace: (part) => ({
      range: keyed.keyProperty.range,
      text: `${keyed.keyName}: In(${part})`,
    }),
  };
}

function keyedOf(
  site: WriteSite,
  target: Target,
  argument: TSESTree.CallExpressionArgument,
): Keyed | undefined {
  if (argument.type === AST_NODE_TYPES.SpreadElement) {
    return undefined;
  }
  if (argument.type === AST_NODE_TYPES.ObjectExpression) {
    return whereKeyed(site, argument);
  }
  return isItemChain(argument, site.loop.item.name) ? primaryKeyed(target, argument) : undefined;
}

function targetOf({ orm, context }: WriteSite): Target | undefined {
  const services = typeServices(context);
  return orm.orm !== 'typeorm' || orm.entity === undefined || services === undefined
    ? undefined
    : { checker: services.program.getTypeChecker(), entity: orm.entity };
}

function writesInBulk(site: WriteSite, { checker, entity }: Target): boolean {
  const unique = hasUniqueKeys(site.context, site.loop.iterable);
  return (
    isModernTypeorm(site.orm.version) &&
    !isSelfReferencing(checker, entity) &&
    !hasPerRowEffects(checker, entity, unique)
  );
}

function isStableData(site: WriteSite, data: TSESTree.CallExpressionArgument | undefined): boolean {
  return (
    data === undefined ||
    (data.type !== AST_NODE_TYPES.SpreadElement &&
      isInvariant(site.context.sourceCode, data, site.repeated))
  );
}

function fitsColumn(site: WriteSite, keyed: Keyed): boolean {
  const column = keyColumn(site.context, site.orm, keyed.keyName);
  return (
    column !== undefined && column.comparable && column.type === scalarOf(site, keyed.keyExpression)
  );
}

export function typeormWrite(site: WriteSite): TypeormWrite | undefined {
  const { call, orm, context } = site;
  const [argument, data] = call.arguments;
  const target = targetOf(site);
  if (
    target === undefined ||
    argument === undefined ||
    ARGUMENT_COUNTS.get(orm.method) !== call.arguments.length ||
    !writesInBulk(site, target)
  ) {
    return undefined;
  }
  const keyed = keyedOf(site, target, argument);
  if (keyed === undefined || !isStableData(site, data) || !fitsColumn(site, keyed)) {
    return undefined;
  }
  return {
    keyExpression: keyed.keyExpression,
    callText: (part) => spliced(context.sourceCode, call.range, [keyed.replace(part)]),
  };
}
