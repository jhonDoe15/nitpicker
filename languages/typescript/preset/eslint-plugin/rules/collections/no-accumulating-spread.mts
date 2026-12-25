import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { type SourceCode } from '../typed/node-views.mts';
import { isFunction, type Callback } from '../typed/syntax-views.mts';
import {
  accumulatingSpreadMessageId,
  accumulatingSpreadMessages,
  propertyMessages,
  spreadSuggestionMessages,
  type RuleMessageId,
  type SpreadKind,
  type SpreadMessageId,
} from './accumulating-spread-messages.mts';
import { loopSites } from './loop-accumulators/loop-spread-sites.mts';
import { isFixedShape } from './spreads/spread-shapes.mts';
import { innerExpression, reduceReport, type Report } from './spreads/reducer-spreads.mts';
import { onlyFixedRepeats } from './costly-forms/scans/fixed-repeats.mts';
import { keepsSnapshots } from './growing-copies/kept-short.mts';
import { repeatedRegion } from './growing-copies/regions.mts';
import { grownProperty, helpedCopy } from './growing-copies/spread-sites.mts';
import { reduceArrayFix } from '../../fixes/collections/reduce/reduce-array-fix.mts';
import { reduceObjectFix } from '../../fixes/collections/reduce/reduce-object-fix.mts';
import { fixable, suggestible } from '../../fixes/support/descriptors.mts';
import { loopPushFix } from '../../fixes/collections/loops/loop-push-fix.mts';
import type { FixPlan } from '../../fixes/support/ranges.mts';
import type { FixPlans } from '../../fixes/edits/plans.mts';

type Variable = TSESLint.Scope.Variable;
type ParameterDefinition = TSESLint.Scope.Definitions.ParameterDefinition;
type VariableDefinition = TSESLint.Scope.Definitions.VariableDefinition;
type LoopFinding = {
  readonly definition: VariableDefinition;
  readonly variable: Variable;
  readonly spread: TSESTree.SpreadElement;
  readonly sourceCode: SourceCode;
};

const { DefinitionType } = TSESLint.Scope;

function parameterReport(
  definition: ParameterDefinition,
  spread: TSESTree.SpreadElement,
  sourceCode: SourceCode,
): Report | undefined {
  const reduced = reduceReport(definition, spread, sourceCode);
  const fn = definition.node;
  if (reduced !== undefined || !isFunction(fn)) {
    return reduced;
  }
  const helped = helpedCopy(sourceCode, spread, { fn, name: definition.name });
  return helped && { kind: helped.kind, descriptor: { node: spread }, primary: false };
}

function loopReport({ definition, variable, spread, sourceCode }: LoopFinding): Report | undefined {
  const declaration = definition.parent;
  if (declaration.kind !== 'let') {
    return undefined;
  }
  const sites = loopSites(variable, declaration, { sourceCode, inner: innerExpression });
  const site = sites?.find((candidate) => candidate.spread === spread);
  if (site === undefined || isHarmless(sourceCode, spread, definition.name)) {
    return undefined;
  }
  const primary = site === sites?.[0];
  return { variable, kind: site.kind, primary, descriptor: { node: spread } };
}

function isHarmless(
  sourceCode: SourceCode,
  spread: TSESTree.SpreadElement,
  name: TSESTree.BindingName,
): boolean {
  const region = repeatedRegion(spread, false);
  const kept =
    region !== undefined &&
    name.type === AST_NODE_TYPES.Identifier &&
    keepsSnapshots(sourceCode, region, name.name);
  return kept || onlyFixedRepeats(sourceCode, spread, name);
}

function resolvedVariable(
  sourceCode: SourceCode,
  identifier: TSESTree.Identifier,
): Variable | undefined {
  return (
    sourceCode
      .getScope(identifier)
      .references.find((reference) => reference.identifier === identifier)?.resolved ?? undefined
  );
}

function bareIdentifier(
  node: TSESTree.Expression,
  sourceCode: SourceCode,
): TSESTree.Identifier | undefined {
  return node.type === AST_NODE_TYPES.Identifier && sourceCode.getTokenBefore(node)?.value !== '('
    ? node
    : undefined;
}

function spreadReport(spread: TSESTree.SpreadElement, sourceCode: SourceCode): Report | undefined {
  const argument = bareIdentifier(spread.argument, sourceCode);
  if (argument === undefined) {
    return undefined;
  }
  const variable = resolvedVariable(sourceCode, argument);
  const definition = variable?.defs[0];
  if (definition?.type === DefinitionType.Parameter) {
    return parameterReport(definition, spread, sourceCode);
  }
  return variable !== undefined && definition?.type === DefinitionType.Variable
    ? loopReport({ definition, variable, spread, sourceCode })
    : undefined;
}

type RuleContext = Readonly<TSESLint.RuleContext<RuleMessageId, []>>;

function fixPlanOf(context: RuleContext, report: Report): FixPlan | undefined {
  if (report.callback === undefined) {
    return undefined;
  }
  if (report.kind === 'reduceObject') {
    return reduceObjectFix(context, report.callback);
  }
  return report.kind === 'reduceArray' ? reduceArrayFix(context, report.callback) : undefined;
}

function pushPlanOf(
  context: RuleContext,
  report: Report,
  messageId: SpreadMessageId,
): FixPlans | undefined {
  return report.kind === 'loopArray' &&
    report.variable !== undefined &&
    report.primary &&
    !messageId.startsWith('domain')
    ? loopPushFix(context, report.variable)
    : undefined;
}

export const rule: TSESLint.RuleModule<RuleMessageId> = {
  meta: {
    type: 'problem',
    fixable: 'code',
    hasSuggestions: true,
    docs: {
      description:
        'Disallow spreading a reduce accumulator or a loop accumulator into its own next value',
    },
    schema: [],
    messages: {
      ...accumulatingSpreadMessages,
      ...propertyMessages,
      ...spreadSuggestionMessages,
    },
  },
  create(context) {
    const { sourceCode } = context;
    return {
      SpreadElement(spread) {
        const property = grownProperty(sourceCode, spread);
        if (property !== undefined && !isFixedShape(spread)) {
          context.report({ node: spread, messageId: 'loopProperty', data: { name: property } });
          return;
        }
        const report = spreadReport(spread, sourceCode);
        if (report !== undefined && !isFixedShape(spread)) {
          const messageId = accumulatingSpreadMessageId(report.kind, context.filename);
          const descriptor = fixable(
            { ...report.descriptor, messageId },
            fixPlanOf(context, report),
          );
          context.report(
            suggestible(descriptor, {
              messageId: 'pushOntoArray',
              plan: pushPlanOf(context, report, messageId),
            }),
          );
        }
      },
    };
  },
};
