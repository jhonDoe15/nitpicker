import type { TSESTree } from '@typescript-eslint/utils';
import { isThenable } from '../../promises/cannot-reject.mts';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { typeCheckedRule } from '../shared/type-checked-rule.mts';
import { isFunctionNode } from '../scope/close-scopes.mts';
import { cacheBinding, checksIdentity, isGuarded, rejectionClears } from './cache-bindings.mts';
import { keptFailureOf, type Known } from './keyed/kept-failures.mts';
import { keptMapsIn } from './keyed/kept-maps.mts';
import { isMadePerOperation } from './keyed/owners/elsewhere/short-lived.mts';

const EXCEPTION =
  ' An exception fits only when keeping the first failure is intended (a startup-only cache).';
const SAFE_FORM =
  'const attempt = start(); {{name}} = attempt; try { return await attempt; } catch (error) { if ({{name}} === attempt) { {{name}} = undefined; } throw error; }';

export const rule = typeCheckedRule({
  description:
    'Require a cached promise to be cleared when its attempt rejects, and only if it still holds that attempt',
  messages: {
    kept: `{{name}} caches a promise and returns it on later calls, but nothing clears it when the attempt rejects, so every later call replays the first failure instead of trying again. Clear it in a catch, only while it still holds this attempt: \`${SAFE_FORM}\`.${EXCEPTION}`,
    stale: `{{name}} is cleared after a rejection without checking that it still holds the failed attempt, so a late failure of an old attempt wipes the newer attempt. Keep the attempt in a variable and clear only if it matches: \`if ({{name}} === attempt) { {{name}} = undefined; }\`.${EXCEPTION}`,
    keptPerKey:
      '{{name}} keeps one promise per key and returns it on later calls, but nothing removes the entry when the attempt rejects, so every later call for that key gets the first failure instead of trying again. Remove the entry in a catch: `const attempt = start(key); {{name}}.set(key, attempt); try { return await attempt; } catch (error) { {{name}}.delete(key); throw error; }`. An exception fits only when a failure is meant to be remembered.',
  },
  listeners: ({ context, sourceCode, program, checker, nodeMap }) => {
    const known: Known = {
      reads: new WeakMap(),
      ownerKeeping: keptMapsIn(sourceCode),
      isShortLived: (owner) => isMadePerOperation(program, nodeMap.get(owner)),
    };
    return {
      AssignmentExpression(assignment: TSESTree.AssignmentExpression) {
        const binding = cacheBinding(sourceCode, assignment);
        const fn = ancestorsOf(assignment).find(isFunctionNode);
        if (
          binding === undefined ||
          fn === undefined ||
          !isThenable(checker, nodeMap.get(assignment.right)) ||
          !isGuarded({ sourceCode, binding, fn }, assignment)
        ) {
          return;
        }
        const clears = rejectionClears(sourceCode, fn, binding);
        const data = { name: binding.text };
        const [firstClear] = clears;
        if (firstClear === undefined) {
          context.report({ node: assignment, messageId: 'kept', data });
        } else if (!clears.some((clear) => checksIdentity(sourceCode, clear, binding))) {
          context.report({ node: firstClear, messageId: 'stale', data });
        }
      },
      CallExpression(call: TSESTree.CallExpression) {
        const name = keptFailureOf({ sourceCode, checker, nodeMap, known }, call);
        if (name !== undefined) {
          context.report({ node: call, messageId: 'keptPerKey', data: { name } });
        }
      },
    };
  },
});
