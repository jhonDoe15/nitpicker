import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  compositionRootOptionsSchema,
  isCompositionRootFile,
  type CompositionRootOptions,
} from '../../boundaries/composition/composition-root-files.mts';
import { nameOf, type SourceCode } from '../../typed/node-views.mts';
import { closeScope, type CloseScope } from '../scope/close-owners.mts';
import { functionName, type FunctionNode } from '../scope/close-scopes.mts';
import {
  type ContainerWithClosers,
  clearsHandle,
  containerWithClosers,
  insidePromiseExecutor,
  isOneShot,
  normalized,
  releasesListener,
  runsOnce,
  timerHandle,
} from './handle-releases.mts';

const REGISTER_METHODS = new Set<string | undefined>(['on', 'addListener', 'addEventListener']);
const TIMERS = new Set<string>(['setTimeout', 'setInterval']);
type Context = Readonly<TSESLint.RuleContext<'listener' | 'timer', CompositionRootOptions>>;

function closerName(owner: { readonly closers: readonly FunctionNode[] }): string | undefined {
  const [first] = owner.closers;
  return first && functionName(first);
}

const EXCEPTION = ' An exception fits only when the emitter or timer dies with this scope.';

function registeringCallee(call: TSESTree.CallExpression): TSESTree.MemberExpression | undefined {
  const { callee } = call;
  return callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    REGISTER_METHODS.has(nameOf(callee.property)) &&
    call.arguments.length >= 2 &&
    !isOneShot(call)
    ? callee
    : undefined;
}

function reportListener(context: Context, call: TSESTree.CallExpression): void {
  const { sourceCode } = context;
  const callee = registeringCallee(call);
  const owner = callee && closeScope(sourceCode, callee.object);
  if (callee === undefined || owner === undefined || runsOnce(call, owner)) {
    return;
  }
  const receiver = normalized(sourceCode, callee.object);
  if (releasesListener(sourceCode, owner.container, receiver)) {
    return;
  }
  context.report({
    node: call,
    messageId: 'listener',
    data: {
      target: `${receiver}.${String(nameOf(callee.property))}(${sourceCode.getText(call.arguments[0])})`,
      closer: closerName(owner),
    },
  });
}

function timerOwner(
  { sourceCode, call }: { readonly sourceCode: SourceCode; readonly call: TSESTree.CallExpression },
  handle: TSESTree.Node | undefined,
  timer: string,
): CloseScope | ContainerWithClosers | undefined {
  if (handle !== undefined) {
    const owner = closeScope(sourceCode, handle);
    if (owner !== undefined) {
      return owner;
    }
  }
  return timer === 'setInterval' ? containerWithClosers(call) : undefined;
}

function startedTimer(call: TSESTree.CallExpression): string | undefined {
  const name = call.callee.type === AST_NODE_TYPES.Identifier ? call.callee.name : undefined;
  return name !== undefined && TIMERS.has(name) && !insidePromiseExecutor(call) ? name : undefined;
}

function reportTimer(context: Context, call: TSESTree.CallExpression): void {
  const { sourceCode } = context;
  const timer = startedTimer(call);
  if (timer === undefined) {
    return;
  }
  const handle = timerHandle(call);
  const owner = timerOwner({ sourceCode, call }, handle, timer);
  const cleared =
    owner !== undefined &&
    handle !== undefined &&
    clearsHandle(sourceCode, owner.container, normalized(sourceCode, handle));
  if (owner === undefined || cleared) {
    return;
  }
  context.report({
    node: call,
    messageId: 'timer',
    data: {
      target: `${timer}(...)`,
      timer,
      clearer: timer === 'setTimeout' ? 'clearTimeout' : 'clearInterval',
      closer: closerName(owner),
    },
  });
}

export const rule: TSESLint.RuleModule<'listener' | 'timer', CompositionRootOptions> = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Require a close function to release the listeners and timers a long-lived scope registers',
    },
    schema: compositionRootOptionsSchema,
    messages: {
      listener: `{{target}} adds a listener to a long-lived emitter, but nothing in this scope removes it, so listeners pile up on each call and keep firing after {{closer}}(). Keep the handler in a variable and remove it with off() in {{closer}}, register it with once, or pass { signal } that {{closer}} aborts.${EXCEPTION}`,
      timer: `{{target}} starts a timer that nothing in this scope clears, so it fires after {{closer}}() and can restart work. Keep the handle (this.timer = {{timer}}(...)) and call {{clearer}}(this.timer) in {{closer}}.${EXCEPTION}`,
    },
  },
  create(context) {
    if (isCompositionRootFile(context)) {
      return {};
    }
    return {
      CallExpression(call: TSESTree.CallExpression) {
        reportListener(context, call);
        reportTimer(context, call);
      },
    };
  },
};
