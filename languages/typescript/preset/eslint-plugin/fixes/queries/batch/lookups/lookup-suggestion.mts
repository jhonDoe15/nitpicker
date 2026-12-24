import type { TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../../../rules/security/security-values.mts';
import type { FixPlans } from '../../../edits/plans.mts';
import { isInvariant } from '../../loops/invariants.mts';
import { isAlwaysReached } from '../../loops/loop-effects.mts';
import { resultDeclarator } from '../../loops/loop-call.mts';
import type { LoopCall } from '../../loops/call/statements.mts';
import { isReadOnlyResult, isStoredResult } from '../../loops/result-uses.mts';
import { hasUniqueKeys } from '../../loops/unique-keys.mts';
import type { OrmCall } from '../../orm/orm-call.mts';
import { lookupFix } from './lookup-fix.mts';
import type { Lookup, Site } from './lookup-plan.mts';
import { prismaLookup } from './prisma-lookup.mts';
import { typeormLookup } from './typeorm-lookup.mts';

export type LookupSuggestion = {
  readonly messageId: 'batchLookup' | 'batchGroups';
  readonly plan: FixPlans;
};

function batchable(site: Site): Lookup | undefined {
  if (!isInvariant(site.context.sourceCode, site.orm.receiver, site.repeated)) {
    return undefined;
  }
  return site.orm.orm === 'typeorm' ? typeormLookup(site) : prismaLookup(site);
}

function isSafeToHoist(site: Site, lookup: Lookup): boolean {
  const { context, declarator, loop } = site;
  if (!isReadOnlyResult(context, declarator, lookup.kind)) {
    return false;
  }
  const shared = isStoredResult(context, declarator) && !hasUniqueKeys(context, loop.iterable);
  return !shared && isAlwaysReached(context, loop);
}

export function lookupSuggestion(
  context: Context,
  call: TSESTree.CallExpression,
  { orm, loop }: { readonly orm: OrmCall; readonly loop: LoopCall },
): LookupSuggestion | undefined {
  const declarator = resultDeclarator(loop, call);
  if (declarator === undefined) {
    return undefined;
  }
  const repeated = { range: loop.range, body: loop.body, target: call };
  const site: Site = { context, call, loop, orm, repeated, declarator };
  const lookup = batchable(site);
  if (lookup === undefined || !isSafeToHoist(site, lookup)) {
    return undefined;
  }
  const plan = lookupFix(site, lookup);
  return plan === undefined
    ? undefined
    : { messageId: lookup.kind === 'row' ? 'batchLookup' : 'batchGroups', plan };
}
