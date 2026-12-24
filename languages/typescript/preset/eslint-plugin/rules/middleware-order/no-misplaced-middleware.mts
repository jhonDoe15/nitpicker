import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import {
  cannotCatch,
  cannotFail,
  cannotParse,
  catchesEverything,
  mountsRoutes,
  parameters,
  passesNoError,
  readsTheStream,
  readsUnparsedBody,
  type Sources,
} from './reached.mts';
import { apps, type App, type Step } from './registrations.mts';
import { importedBindings } from './syntax.mts';

type Messages = 'lateParser' | 'earlyHandler' | 'threeParameters';
type Context = Readonly<TSESLint.RuleContext<Messages, []>>;

function readerBefore(sources: Sources, before: readonly Step[]): TSESTree.Node | undefined {
  for (const step of before) {
    if (step.kind === 'route' && readsUnparsedBody(sources, step.handlers)) {
      return step.call;
    }
    if (step.kind === 'passed' && readsUnparsedBody(sources, [step.callee])) {
      return step.callee;
    }
  }
  return undefined;
}

function mayParse(sources: Sources, step: Step): boolean {
  if (step.kind === 'route') {
    return false;
  }
  if (step.kind === 'passed') {
    return !cannotParse(sources, step.callee);
  }
  return (
    step.kind === 'parser' ||
    step.kind === 'scoped' ||
    !step.handlers.every((handler) => cannotParse(sources, handler))
  );
}

function mayCatch(sources: Sources, step: Step): boolean {
  if (step.kind === 'passed') {
    return !cannotCatch(sources, step.callee);
  }
  return step.kind === 'use' && !step.handlers.every((handler) => cannotCatch(sources, handler));
}

function isRouted(sources: Sources, step: Step): boolean {
  if (step.kind === 'use') {
    return step.handlers.some((handler) => mountsRoutes(sources, handler));
  }
  return step.kind === 'passed' || (step.kind === 'route' && !cannotFail(sources, step.handlers));
}

function checkParsers(context: Context, sources: Sources, app: App): void {
  const { steps } = app;
  if (app.router || app.parserElsewhere || readsTheStream(sources)) {
    return;
  }
  for (const [at, step] of steps.entries()) {
    const before = steps.slice(0, at);
    if (step.kind !== 'parser' || before.some((earlier) => mayParse(sources, earlier))) {
      continue;
    }
    const reader = readerBefore(sources, before);
    if (reader !== undefined) {
      context.report({
        node: step.call,
        messageId: 'lateParser',
        data: { line: reader.loc.start.line },
      });
    }
  }
}

function namedLikeAnErrorHandler(names: readonly string[]): boolean {
  const [error, request, response] = names;
  return (
    names.length === 3 &&
    /^(?:err|error)$/u.test(error ?? '') &&
    /^_*(?:req|request)$/u.test(request ?? '') &&
    /^_*(?:res|response)$/u.test(response ?? '')
  );
}

function ownsTheFailure(sources: Sources, previous: Step | undefined): boolean {
  if (previous?.kind === 'use') {
    return !previous.handlers.every((handler) => passesNoError(sources, handler));
  }
  return previous?.kind === 'parser' || previous?.kind === 'scoped';
}

function checkHandlers(context: Context, sources: Sources, steps: readonly Step[]): void {
  for (const [at, step] of steps.entries()) {
    if (step.kind !== 'use') {
      continue;
    }
    for (const handler of step.handlers) {
      if (namedLikeAnErrorHandler(parameters(sources, handler))) {
        context.report({ node: handler, messageId: 'threeParameters' });
      }
    }
    const handler = step.handlers.find((given) => parameters(sources, given).length === 4);
    const later = steps.slice(at + 1);
    if (
      handler !== undefined &&
      !steps.slice(0, at).some((earlier) => isRouted(sources, earlier)) &&
      catchesEverything(sources, handler) &&
      !ownsTheFailure(sources, steps[at - 1]) &&
      later.some((next) => next.kind === 'route' || next.kind === 'passed') &&
      !later.some((next) => mayCatch(sources, next))
    ) {
      context.report({ node: handler, messageId: 'earlyHandler' });
    }
  }
}

export const rule: TSESLint.RuleModule<Messages> = {
  meta: {
    type: 'problem',
    docs: { description: 'Register Express middleware where it takes effect' },
    schema: [],
    messages: {
      lateParser:
        'Express runs handlers in registration order: what is registered on line {{line}} reads `req.body` before ' +
        'this parser has run, so it sees `undefined`. Register the parser first.',
      earlyHandler:
        'This error handler is registered before the routes, so errors from the routes after it never reach it and ' +
        'Express answers them itself. Register it after the routes.',
      threeParameters:
        'Express tells an error handler apart by its four parameters. With three it is ordinary middleware: errors ' +
        'skip it, and the first parameter receives the request. Add `next` as the fourth.',
    },
  },
  defaultOptions: [],
  create: (context) => ({
    'Program:exit': (program) => {
      const keys = context.sourceCode.visitorKeys;
      const bindings = importedBindings(program, keys);
      const sources = { source: context.sourceCode, filename: context.filename, bindings };
      for (const app of apps(program, bindings, keys)) {
        checkParsers(context, sources, app);
        checkHandlers(context, sources, app.steps);
      }
    },
  }),
};
