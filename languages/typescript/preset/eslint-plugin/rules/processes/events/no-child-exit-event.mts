import { type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { subprocessBindings } from '../../analysis/subprocess-calls.mts';
import type { SourceCode } from '../../typed/node-views.mts';
import {
  childOf,
  defaultsExitCode,
  enclosingFunction,
  listener,
  listensFor,
  usesAny,
  awaitsInside,
  collectedOutput,
  discardsOutput,
  testsSignal,
} from './child-events.mts';

function outputOf(
  sourceCode: SourceCode,
  scope: TSESTree.Node,
  child: string | undefined,
): { readonly closes: boolean; readonly collected: ReadonlySet<string> } {
  return child === undefined
    ? { closes: false, collected: new Set() }
    : {
        closes: listensFor({ node: scope, source: sourceCode }, { child, event: 'close' }),
        collected: collectedOutput(sourceCode, scope, child),
      };
}

function isLossy(handler: TSESTree.Node | undefined, collected: ReadonlySet<string>): boolean {
  return (
    !awaitsInside(handler) &&
    !testsSignal(handler) &&
    (usesAny(handler, collected) || defaultsExitCode(handler))
  );
}

export const rule: TSESLint.RuleModule<'useClose'> = {
  meta: {
    type: 'problem',
    docs: {
      description:
        "Require waiting for a child process on 'close' when its output or exit code is used",
    },
    schema: [],
    messages: {
      useClose:
        "'exit' can fire before the child's stdout and stderr are drained, so the last chunk of output is lost, and a child killed by a signal passes code null, which a default such as `code ?? 0` turns into success. Wait on 'close' with (code, signal) and treat a signal or a missing code as failure, or use `events.once(child, 'close')`. An 'exit' listener that only logs or cleans up and reads no output is fine.",
    },
  },
  create(context) {
    const { sourceCode } = context;
    const bindings = subprocessBindings(sourceCode.ast);
    return {
      CallExpression(call: TSESTree.CallExpression) {
        const heard = listener(call);
        if (heard?.event !== 'exit') {
          return;
        }
        const child = childOf(sourceCode, heard.receiver, bindings);
        if (child === undefined) {
          return;
        }
        const scope = enclosingFunction(child.node) ?? sourceCode.ast;
        const { closes, collected } = outputOf(sourceCode, scope, child.text);
        if (!closes && !discardsOutput(child) && isLossy(heard.handler, collected)) {
          context.report({ node: call, messageId: 'useClose' });
        }
      },
    };
  },
};
