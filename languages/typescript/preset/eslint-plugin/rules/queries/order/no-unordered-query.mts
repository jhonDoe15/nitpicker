import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { AGGREGATE_GAP } from '../../../../../../../shared/rules/queries/sql-order.mts';
import { stringValue } from '../../analysis/constant-resolution.mts';
import { memberName, unwrapped, type Context } from '../../security/security-values.mts';
import { nameOf } from '../../typed/node-views.mts';
import {
  chainSteps,
  isOpaque,
  isOrdered,
  isOutermostStep,
  isWrite,
  queryChain,
  queryScope,
  type QueryChain,
  type Step,
} from '../query-chains.mts';
import { KYSELY, type ChainScope } from '../chains/chain-libraries.mts';
import { sqlGaps } from '../query-texts.mts';
import { unsortedModelPage } from '../chains/mongoose-models.mts';
import { unorderedOptionPages } from './query-options.mts';
import { onlyCountedText } from './uses/counted-rows.mts';
import { isOrderFreeChain, isSingleRow, PAGE_STEPS } from './uses/order-free.mts';

const AGGREGATE = 'aggregate';
const SELECTION_STEPS = new Set<string | undefined>([
  'select',
  'selectAll',
  'addSelect',
  'columns',
]);
const COUNT_STEPS = new Set<string | undefined>(['count', 'countAll', 'countDistinct']);
const CONSTANT_SELECTION =
  /\b(?:count(?:All|Distinct)?|max|min|sum|avg)\s*\(|\.lit\s*\(|\bexists\s*\(|\bsql(?:<[^>]*>)?\s*`\s*1\s*`|^['"`]\s*1\s*(?:as\s+\w+)?['"`]$/u;
const SQL_AGGREGATE = /\b(?:COUNT|MAX|MIN|SUM|AVG)\s*\(/u;
const ROW_BY_ROW = /\b(?:over|select(?:From)?)\b/iu;
const SEVERAL_ROWS_STEP = /^(?:addGroupBy|groupBy|union|intersect|except)/u;
const AGGREGATE_NAMES = new Set<string | undefined>(['array_agg', 'json_agg', 'jsonb_agg']);
const AGGREGATE_STEPS = new Set<string | undefined>(['jsonAgg']);
const FORM_LENGTH = 40;
const EXCEPTION =
  'An exception fits only a query whose rows are known to come back in one order anyway, such as a primary-key lookup.';
const AGGREGATE_EXCEPTION =
  'An exception fits only a nested list that is a set, whose callers never depend on its order; add the path to "exceptions" with that reason.';

function stepForm(context: Context, step: Step): string {
  const name = String(step.name);
  const text = `${name}(${step.call.arguments.map((argument) => context.sourceCode.getText(argument)).join(', ')})`;
  return text.length > FORM_LENGTH || text.includes('\n') ? `${name}(...)` : text;
}

function selectsOneValue(context: Context, selection: TSESTree.Node): boolean {
  const parts =
    selection.type === AST_NODE_TYPES.ObjectExpression ? selection.properties : [selection];
  const texts = parts.map((part) => context.sourceCode.getText(part));
  return (
    texts.length > 0 && texts.every((text) => SQL_AGGREGATE.test(text) && !ROW_BY_ROW.test(text))
  );
}

function isConstantSelection(context: Context, steps: Step[]): boolean {
  const hasSeveralRows = steps.some(
    ({ name }) => name !== undefined && SEVERAL_ROWS_STEP.test(name),
  );
  const selections = steps.filter(
    (step) => SELECTION_STEPS.has(step.name) || COUNT_STEPS.has(step.name),
  );
  return (
    selections.length > 0 &&
    selections.every(
      (step) =>
        COUNT_STEPS.has(step.name) ||
        (step.call.arguments.length > 0 &&
          step.call.arguments.every(
            (argument) =>
              CONSTANT_SELECTION.test(context.sourceCode.getText(argument)) ||
              (!hasSeveralRows && selectsOneValue(context, argument)),
          )),
    )
  );
}

function unorderedPageStep(context: Context, chain: QueryChain): Step | undefined {
  if (isWrite(chain) || isOpaque(chain) || isOrdered(chain)) {
    return undefined;
  }
  const page = chain.steps.find((step) => PAGE_STEPS.has(step.name));
  const existence = isSingleRow(chain.steps) && isConstantSelection(context, chain.steps);
  return page === undefined || existence ? undefined : page;
}

function insideExists(node: TSESTree.Node): boolean {
  const call = node.parent;
  const callee =
    call?.type === AST_NODE_TYPES.CallExpression &&
    call.arguments.some((argument) => argument === node)
      ? unwrapped(call.callee)
      : undefined;
  const name =
    callee?.type === AST_NODE_TYPES.MemberExpression ? memberName(callee) : nameOf(callee);
  return name === 'exists' || name === 'notExists';
}

function isAggregateStep(step: Step): boolean {
  const first = stringValue(unwrapped(step.call.arguments[0]));
  return AGGREGATE_STEPS.has(step.name) || (step.name === 'agg' && AGGREGATE_NAMES.has(first));
}

function unorderedAggregateStep(steps: Step[]): Step | undefined {
  const index = steps.findIndex((step) => isAggregateStep(step));
  const ordered = steps.slice(index + 1).some((step) => step.name === 'orderBy');
  return index === -1 || ordered ? undefined : steps[index];
}

function isJsonArrayFrom(scope: ChainScope, call: TSESTree.CallExpression): boolean {
  const callee = unwrapped(call.callee);
  const binding =
    callee.type === AST_NODE_TYPES.Identifier ? scope.bindings.get(callee.name) : undefined;
  return (
    binding?.source.startsWith('kysely/helpers/') === true && binding.imported === 'jsonArrayFrom'
  );
}

function unorderedSubquery(argument: TSESTree.Node | undefined): boolean {
  if (argument === undefined) {
    return false;
  }
  const { steps } = chainSteps(argument);
  const names = new Set(steps.map((step) => step.name));
  return names.has('selectFrom') && !isOrdered({ names }) && !isOpaque({ names });
}

type Tracker = {
  readonly context: Context;
  readonly scope: ChainScope;
  readonly reported: Set<string>;
};
type MessageId = 'page' | typeof AGGREGATE;

function report(
  { context, reported }: Tracker,
  node: TSESTree.Node,
  { messageId, form }: { readonly messageId: MessageId; readonly form: string },
): void {
  const key = JSON.stringify([node.range, messageId, form]);
  if (!reported.has(key)) {
    reported.add(key);
    context.report({ node, messageId, data: { form } });
  }
}

function reportStep(tracker: Tracker, step: Step, messageId: MessageId): void {
  report(tracker, step.property, { messageId, form: stepForm(tracker.context, step) });
}

function checkPage(tracker: Tracker, node: TSESTree.CallExpression): void {
  const { context, scope } = tracker;
  const chain = insideExists(node) ? undefined : queryChain(scope, node);
  const page = chain === undefined ? undefined : unorderedPageStep(context, chain);
  if (page !== undefined && chain !== undefined && !isOrderFreeChain(context, chain, node)) {
    reportStep(tracker, page, 'page');
  }
}

function checkChain(tracker: Tracker, node: TSESTree.CallExpression): void {
  const { scope } = tracker;
  checkPage(tracker, node);
  const modelPage = unsortedModelPage(scope, node);
  if (modelPage !== undefined) {
    reportStep(tracker, modelPage, 'page');
  }
  const aggregate = scope.libraries.has(KYSELY)
    ? unorderedAggregateStep(chainSteps(node).steps)
    : undefined;
  if (aggregate !== undefined) {
    reportStep(tracker, aggregate, AGGREGATE);
  }
}

function checkText(tracker: Tracker, node: TSESTree.Node): void {
  for (const gap of sqlGaps(tracker.context, node)) {
    if (gap.kind === AGGREGATE_GAP) {
      report(tracker, node, { messageId: AGGREGATE, form: gap.form });
    } else if (!onlyCountedText(tracker.context, node)) {
      report(tracker, node, { messageId: 'page', form: gap.form });
    }
  }
}

export const rule: TSESLint.RuleModule<'page' | typeof AGGREGATE, readonly []> = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Disallow a page of rows (limit, offset, take, skip or a cursor) or an array_agg/json_agg list with no ORDER BY, whose order is undefined',
    },
    schema: [],
    messages: {
      page: `{{form}} picks a page of rows that has no ORDER BY, so which rows come back, and in which order, is up to the database and can change between runs. Order on a unique key before the page, or add a tie-breaker after a non-unique key: .orderBy('createdAt', 'desc').orderBy('id'). ${EXCEPTION}`,
      [AGGREGATE]: `{{form}} builds a list with no ORDER BY, so its elements come back in whatever order the database reads them, and a test that compares the whole list can fail at random. Order inside the aggregate (json_agg(t ORDER BY t.name), eb.fn.jsonAgg('t').orderBy('t.name')) or give jsonArrayFrom a subquery with orderBy. ${AGGREGATE_EXCEPTION}`,
    },
  },
  create(context) {
    const tracker: Tracker = { context, scope: queryScope(context), reported: new Set() };
    const { scope } = tracker;

    return {
      CallExpression(node) {
        if (isJsonArrayFrom(scope, node) && unorderedSubquery(node.arguments[0])) {
          report(tracker, node, { messageId: AGGREGATE, form: 'jsonArrayFrom(...)' });
        }
        for (const page of unorderedOptionPages(scope, node)) {
          report(tracker, page, {
            messageId: 'page',
            form: context.sourceCode.getText(page).slice(0, FORM_LENGTH),
          });
        }
        if (
          unwrapped(node.callee).type === AST_NODE_TYPES.MemberExpression &&
          isOutermostStep(node)
        ) {
          checkChain(tracker, node);
        }
      },
      Literal: (node) => {
        checkText(tracker, node);
      },
      TemplateLiteral: (node) => {
        checkText(tracker, node);
      },
      TaggedTemplateExpression: (node) => {
        checkText(tracker, node);
      },
    };
  },
};
