import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import { suggestible } from '../../../fixes/support/descriptors.mts';
import { optionalReporter } from '../../support/optional-report.mts';
import { arrayMembership } from './array-membership.mts';
import { keyedLookup } from './keyed-lookup.mts';
import { membershipScan } from './scans/membership-scan.mts';
import { sortedExtreme } from './sorted-extreme.mts';
import { listAsMap } from './matches/list-as-map.mts';
import { nestedLookup } from './matches/nested-lookup.mts';
import { rebuiltTable } from './tables/rebuilt-table.mts';
import { extremeFix } from './fixes/extreme/extreme-fix.mts';
import { mapFix } from './fixes/map/map-fix.mts';
import { setFix } from './fixes/set/set-fix.mts';

const EXCEPTION = 'An exception fits only for a list that always stays a handful of items.';

type MessageId = keyof typeof costlyCollectionMessages;

const costlyCollectionMessages = {
  arrayAsSet: `\`{{name}}\` is appended to and searched with \`{{method}}\`, so every search scans the whole array. Keep it in a \`Set\`: \`add\` to append and \`has\` to test (\`[...set]\` gives the items back in insertion order). ${EXCEPTION}`,
  groupInLoop: `\`{{name}}.filter\` compares \`{{key}}\` against every item, once per iteration, item or event. Group the items once, outside the loop, with \`Map.groupBy\` on what is compared (for two values, one key made of both, as \`JSON.stringify([item.a, item.b])\`), and use \`get\` with \`?? []\`. ${EXCEPTION}`,
  scanInLoop: `\`{{name}}.{{method}}({{value}})\` scans the whole array once per iteration or item, and the array does not change in between. Build a \`Set\` of its items once, before the loop, and use \`has\` (for \`indexOf\`, a \`Map\` from item to position). The cost matters when both lists can be large. ${EXCEPTION}`,
  listAsMap: `\`{{name}}\` is appended to and searched by \`{{key}}\`, so every search scans everything collected so far. Keep the items in a \`Map\` keyed by \`{{key}}\`: \`get\` to find and \`set\` to add (\`[...map.values()]\` gives the items back in insertion order). ${EXCEPTION}`,
  nestedLookup: `This loop walks all of \`{{name}}\` for every element only to find the items whose \`{{key}}\` matches. Build a \`Map\` keyed by \`{{key}}\` once, before the outer loop (\`Map.groupBy\` when several items can match), and use \`get\`. ${EXCEPTION}`,
  lookupInLoop: `\`{{name}}.{{method}}\` compares \`{{key}}\` against every item, once per iteration, item or event. Build a \`Map\` keyed by \`{{key}}\` once, outside the loop or handler, and use \`get\` (for \`some\`, a \`Set\` of keys and \`has\`). ${EXCEPTION}`,
  rebuiltTable: `\`{{table}}\` is built again for every item although \`{{list}}\` stays the same, so every item walks the whole list. Build it once, before the loop, and pass it to the code that searches it. ${EXCEPTION}`,
  useMap:
    'Build a `Map` by the key once before the loop and use `get` (a `Set` of keys and `has` for `some`).',
  useReduce:
    'Take the first or last in one `reduce` pass, starting from `undefined`, instead of sorting the whole array.',
  useSet: 'Keep the items in a `Set`: `new Set<T>()`, `add`, `has` and `size`.',
  sortForExtreme: `\`{{method}}\` sorts the whole array only to take its first or last element. Take the smallest or largest in one pass: \`xs.reduce((best, x) => (compare(x, best) < 0 ? x : best))\`, or \`Math.min\`/\`Math.max\` for a few numbers. ${EXCEPTION}`,
};

type Context = Readonly<TSESLint.RuleContext<MessageId, []>>;
type Finding = TSESLint.ReportDescriptor<MessageId>;

function extremeFinding(context: Context, call: TSESTree.CallExpression): Finding | undefined {
  const extreme = sortedExtreme(context.sourceCode, call);
  const plan = extreme === undefined ? undefined : extremeFix(context, call);
  return extreme && suggestible<MessageId>(extreme, { messageId: 'useReduce', plan });
}

function callFinding(context: Context, call: TSESTree.CallExpression): Finding | undefined {
  const collected = listAsMap(context, call);
  if (collected !== undefined) {
    return collected;
  }
  const lookup = keyedLookup(context, call);
  if (lookup === undefined) {
    return membershipScan(context, call) ?? extremeFinding(context, call);
  }
  if (lookup.messageId === 'groupInLoop') {
    const { fixable: _, ...group } = lookup;
    return group;
  }
  const { fixable, ...finding } = lookup;
  const plan = fixable ? mapFix(context, call) : undefined;
  return suggestible<MessageId>(finding, { messageId: 'useMap', plan });
}

export const rule: TSESLint.RuleModule<MessageId> = {
  meta: {
    type: 'problem',
    hasSuggestions: true,
    docs: {
      description:
        'Disallow collection forms that have a cheaper equivalent: an array used as a set, a keyed find, filter or membership scan in a loop, a table built again for every item, and a sort to take one end',
    },
    schema: [],
    messages: costlyCollectionMessages,
  },
  create(context) {
    const { sourceCode } = context;
    const report = optionalReporter(context);
    function nested(node: Parameters<typeof nestedLookup>[1]): void {
      report(nestedLookup(context, node));
    }
    return {
      ForOfStatement: nested,
      ForStatement: nested,
      VariableDeclarator(declarator) {
        const finding = arrayMembership(sourceCode, declarator);
        if (finding !== undefined) {
          const plan = setFix(context, declarator);
          report(suggestible<MessageId>(finding, { messageId: 'useSet', plan }));
        }
      },
      NewExpression(built) {
        report(rebuiltTable(context, built));
      },
      CallExpression(call) {
        nested(call);
        report(rebuiltTable(context, call));
        report(callFinding(context, call));
      },
    };
  },
};
