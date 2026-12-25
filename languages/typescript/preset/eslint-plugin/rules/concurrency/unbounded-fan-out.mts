import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import { limitWrapFix } from '../../fixes/concurrency/limit-wrap-fix.mts';
import { mapToPMapFix } from '../../fixes/concurrency/map-to-p-map-fix.mts';
import { pMapFix } from '../../fixes/concurrency/p-map-fix.mts';
import { suggestible } from '../../fixes/support/descriptors.mts';
import type { ReportFix } from '../../fixes/support/ranges.mts';
import type { Context } from '../security/security-values.mts';
import { createBounds, type Bounds } from './bounds.mts';
import { isLimitedCollection } from './collections/limited-collections.mts';
import { createIo, type Io } from './fan-out-io.mts';
import type { ClientSpec } from './io-origin.mts';
import { projectCall, type ProjectCalls } from './limits/project-calls.mts';
import type { Invocation } from './origins/origin-types.mts';
import {
  combinatorName,
  callsOf,
  mappings,
  workerOf,
  type CombinatorName,
  type Site,
  type Worker,
} from './sites.mts';

type FunctionNode =
  TSESTree.ArrowFunctionExpression | TSESTree.FunctionExpression | TSESTree.FunctionDeclaration;
type Found = {
  readonly kind: ClientSpec['kind'];
  readonly operation: string;
  readonly via?: string;
};
export type FanOutScope = {
  readonly context: Context;
  readonly bounds: Bounds;
  readonly io: Io;
  readonly calls?: ProjectCalls;
};
type Entry = {
  readonly worker: Worker;
  readonly depth: number;
  readonly origin: Invocation | undefined;
};
type Hit = {
  readonly call: Invocation;
  readonly kind: ClientSpec['kind'];
  readonly via?: string;
};
type HelperCall = { readonly call: Invocation; readonly helper: FunctionNode };
export type SuggestedFix = {
  readonly messageId: string;
  readonly plan: ReportFix | undefined;
  readonly data?: Readonly<Record<string, string>>;
};
type Group = {
  readonly node: TSESTree.CallExpression;
  readonly combinator: string;
  readonly sites: readonly Site[];
  readonly fix: SuggestedFix;
};

const MAX_HELPER_DEPTH = 3;
const MAX_TEXT = 50;
const TARGETS: Readonly<Record<string, string>> = {
  remote: 'remote service',
  message: 'broker',
};

function labelOf(context: Context, call: Invocation): string {
  const text = context.sourceCode.getText(call.callee);
  return text.length <= MAX_TEXT ? `${text}()` : 'a call';
}

function foundAt(scope: FanOutScope, entry: Entry, hit: Hit): Found {
  const operation = labelOf(scope.context, hit.call);
  if (entry.depth === 0 || entry.origin === undefined) {
    return { kind: hit.kind, operation, ...(hit.via !== undefined && { via: hit.via }) };
  }
  return { kind: hit.kind, operation: labelOf(scope.context, entry.origin), via: operation };
}

function callStep(
  scope: FanOutScope,
  entry: Entry,
  call: Invocation,
): { readonly found?: Found; readonly helper?: FunctionNode } {
  const kind = scope.io.ioKind(call);
  if (kind !== undefined) {
    return { found: foundAt(scope, entry, { call, kind }) };
  }
  const helper = entry.depth < MAX_HELPER_DEPTH ? scope.io.helperOf(call) : undefined;
  if (helper !== undefined) {
    return { helper };
  }
  const inProject = scope.calls?.(scope.context, call, entry.depth);
  return inProject === undefined ? {} : { found: foundAt(scope, entry, { call, ...inProject }) };
}

function inspect(
  scope: FanOutScope,
  entry: Entry,
): { readonly found?: Found; readonly helpers: HelperCall[] } {
  const { fn, root } = entry.worker;
  const helpers: HelperCall[] = [];
  if (fn !== undefined && scope.bounds.acquiresIn(fn)) {
    return { helpers };
  }
  for (const call of callsOf(entry.worker)) {
    if (scope.bounds.wrapsInFunction(call, root)) {
      continue;
    }
    const { found, helper } = callStep(scope, entry, call);
    if (found !== undefined) {
      return { found, helpers };
    }
    if (helper !== undefined) {
      helpers.push({ call, helper });
    }
  }
  return { helpers };
}

export function remoteIn(scope: FanOutScope, worker: Worker): Found | undefined {
  const seen = new Set<FunctionNode>();
  const pending: Entry[] = [{ worker, depth: 0, origin: undefined }];
  for (const entry of pending) {
    const { found, helpers } = inspect(scope, entry);
    if (found !== undefined) {
      return found;
    }
    for (const { call, helper } of helpers.filter((item) => !seen.has(item.helper))) {
      seen.add(helper);
      pending.push({
        worker: { root: helper, fn: helper },
        depth: entry.depth + 1,
        origin: entry.depth === 0 ? call : entry.origin,
      });
    }
  }
  return undefined;
}

function viaText(found: Found): string {
  if (found.via === undefined) {
    return '';
  }
  const verb = found.kind === 'message' ? 'publishes through' : 'calls';
  return ` (which ${verb} \`${found.via}\`)`;
}

export function reportSites(
  scope: FanOutScope,
  at: {
    readonly node: TSESTree.Node;
    readonly messageId: string;
    readonly data: Readonly<Record<string, string>>;
    readonly sites: readonly Site[];
    readonly fix: SuggestedFix;
    readonly calls?: ProjectCalls;
  },
  textOf: (collection: TSESTree.Node) => string,
): void {
  const { context } = scope;
  const reported = new Set();
  const unlimited = at.sites.filter(
    ({ collection }) => !isLimitedCollection(context, collection, at.node),
  );
  for (const { collection, worker } of unlimited) {
    const found =
      remoteIn(scope, worker) ?? (at.calls && remoteIn({ ...scope, calls: at.calls }, worker));
    const text = textOf(collection);
    const key = JSON.stringify([found?.operation, text]);
    if (found === undefined || reported.has(key)) {
      continue;
    }
    reported.add(key);
    const descriptor: TSESLint.ReportDescriptor<string> = {
      node: at.node,
      messageId: at.messageId,
      data: {
        ...at.data,
        operation: found.operation,
        via: viaText(found),
        collection: text.length <= MAX_TEXT ? text : 'the collection',
        target: TARGETS[found.kind],
      },
    };
    context.report(suggestible(descriptor, at.fix));
  }
}

function reportGroup(scope: FanOutScope, group: Group): void {
  const { context } = scope;
  const { node, combinator, sites, fix } = group;
  const data = { combinator };
  const at = { node, messageId: 'unbounded', data, sites, fix, calls: projectCall };
  reportSites(scope, at, (collection) => context.sourceCode.getText(collection));
}

function mentionsPMap(context: Context): boolean {
  return context.sourceCode.text.includes('p-map');
}

export function lazyScope(context: Context): FanOutScope {
  let bounds: Bounds | undefined;
  let io: Io | undefined;
  return {
    context,
    get bounds() {
      bounds ??= createBounds(context);
      return bounds;
    },
    get io() {
      io ??= createIo(context);
      return io;
    },
  };
}

function fixOf(
  context: Context,
  node: TSESTree.CallExpression,
  combinator: CombinatorName,
): SuggestedFix {
  return combinator === 'Promise.all'
    ? { messageId: 'usePMap', plan: mapToPMapFix(context, node) }
    : { messageId: 'useLimit', plan: limitWrapFix(context, node) };
}

export const rule: TSESLint.RuleModule<'unbounded' | 'addConcurrency' | 'usePMap' | 'useLimit'> = {
  meta: {
    type: 'problem',
    hasSuggestions: true,
    docs: { description: 'Bound the concurrency of remote calls started per element' },
    schema: [],
    messages: {
      unbounded:
        "{{combinator}} starts {{operation}}{{via}} for every element of `{{collection}}` at once, so a large collection exhausts the {{target}}'s connections or rate limit. Run each call through a limiter created once outside the loop (`const limit = pLimit(8)`, then `limit(() => send(item))`), await fixed-size chunks, or make one batch call when the API has one. An exception fits only when the collection is always small.",
      usePMap:
        'Run the calls through `pMap` with a limit of 8. The results keep their order, and after a failure no new calls start (`Promise.all` starts them all).',
      useLimit:
        'Create a limiter of 8 in this function and run each call through it. Calls wait for a free slot, so they start later than before, and a callback that throws synchronously now ends up as a rejected result.',
      addConcurrency:
        'Add `{ concurrency: 8 }` so that at most 8 calls run at once. The results keep their order.',
    },
  },
  create(context) {
    const scope = lazyScope(context);
    return {
      CallExpression(node) {
        const combinator = combinatorName(context, node);
        if (combinator !== undefined) {
          reportGroup(scope, {
            node,
            combinator,
            sites: mappings(context, node.arguments[0] ?? node),
            fix: fixOf(context, node, combinator),
          });
        } else if (mentionsPMap(context) && scope.bounds.isUnboundedPMap(node)) {
          const worker = workerOf(context, node.arguments[1]);
          const [collection] = node.arguments;
          const sites =
            worker === undefined || collection === undefined ? [] : [{ collection, worker }];
          const plan = pMapFix(context.sourceCode, node);
          reportGroup(scope, {
            node,
            combinator: 'pMap',
            sites,
            fix: { messageId: 'addConcurrency', plan },
          });
        }
      },
    };
  },
};
