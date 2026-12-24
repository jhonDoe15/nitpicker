import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { connectedProps } from '../derived-values/connect-props.mts';
import { freshSelected } from '../derived-values/fallbacks.mts';
import { functionOf } from '../derived-values/named-functions.mts';
import { storeHookOf, type StoreHook } from './store-hooks.mts';

type MessageId = 'reduxSelector' | 'zustandSelector' | 'connectSelector';

const selectorPositions: Readonly<Record<StoreHook, number>> = {
  redux: 0,
  zustand: 0,
  'zustand-store': 1,
};
const messageIds: Readonly<Record<StoreHook, MessageId>> = {
  redux: 'reduxSelector',
  zustand: 'zustandSelector',
  'zustand-store': 'zustandSelector',
};

export const rule: TSESLint.RuleModule<MessageId> = {
  meta: {
    type: 'problem',
    docs: {
      description: 'Disallow store selectors that return a new object or array on every call',
    },
    schema: [],
    messages: {
      reduxSelector:
        'This `useSelector` selector returns {{what}}, made anew on each call that reaches it (a fallback is reached whenever the value is missing), so the component then renders again after every dispatched action, whatever it changed. Select each stored value with its own `useSelector` call, move the work into a `createSelector` selector, or pass `shallowEqual` as the second argument. An exception fits only when the component must render on every action.',
      zustandSelector:
        'This store selector returns {{what}}, made anew on each call that reaches it (a fallback is reached whenever the value is missing): Zustand 5 then throws "Maximum update depth exceeded" and Zustand 4 renders the component on every store change. Select each stored value with its own call or wrap the selector in `useShallow(...)`. An exception fits only when the component must render on every store change.',
      connectSelector:
        '`{{prop}}` is {{what}}, made anew on each call of this function for `connect` that reaches it (a fallback is reached whenever the value is missing), so the component then renders again after every dispatched action, whatever it changed. Pick the stored value and work the rest out in the component with `useMemo`, or move the work into a `createSelector` selector made once for each component.',
    },
  },
  create(context) {
    const reported = new Set<TSESTree.Node>();
    function reportConnectedProps(node: TSESTree.CallExpression): void {
      for (const { value, prop, what } of connectedProps(context, node)) {
        if (!reported.has(value)) {
          reported.add(value);
          context.report({ node: value, messageId: 'connectSelector', data: { prop, what } });
        }
      }
    }
    return {
      CallExpression(node: TSESTree.CallExpression) {
        reportConnectedProps(node);
        const selector = node.arguments.at(-1);
        if (node.callee.type !== AST_NODE_TYPES.Identifier || selector === undefined) {
          return;
        }
        const written = functionOf(context.sourceCode, selector);
        const what = written === undefined ? undefined : freshSelected(context.sourceCode, written);
        const hook = what === undefined ? undefined : storeHookOf(context, node.callee);
        if (
          what !== undefined &&
          hook !== undefined &&
          node.arguments.length === selectorPositions[hook] + 1
        ) {
          context.report({ node: selector, messageId: messageIds[hook], data: { what } });
        }
      },
    };
  },
};
