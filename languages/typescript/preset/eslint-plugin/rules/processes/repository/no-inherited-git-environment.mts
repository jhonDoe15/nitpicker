import path from 'node:path';
import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { resolveConstant, type SourceContext } from '../../analysis/constant-resolution.mts';
import { staticText } from '../../child-heaps/child-calls.mts';
import { calleeMethod, trackedBindings } from '../process-callees.mts';
import { isGit, ofLine, ofList, type GitCommand } from './git-command.mts';
import { cleansEnvironment, cleansProcess } from './git-cleaning.mts';
import { environmentOf, movesWithInheritedEnvironment } from './git-options.mts';

const NODE_FILE_FORMS = new Set(['spawn', 'spawnSync', 'execFile', 'execFileSync']);
const NODE_SHELL_FORMS = new Set(['exec', 'execSync']);
const EXECA_FILE_FORMS = new Set(['execa', 'execaSync']);
const EXECA_SHELL_FORMS = new Set(['execaCommand', 'execaCommandSync']);

const TEST_CODE =
  /(?:^|\/)(?:__tests__|test|test-support|tests|e2e|testing)\/|\.(?:test|spec|e2e)\.[cm]?[jt]sx?$/u;
const TEMPORARY_FOLDER =
  /\b(?:mkdtemp(?:Sync)?|tmpdir|temporaryDirectory|tempy|getTempDir|tmp-promise)\b/u;

type Run = {
  readonly command: GitCommand;
  readonly options: TSESTree.Node | undefined;
  readonly execa: boolean;
};

function lineOf(context: SourceContext, node: TSESTree.Node | undefined): string | undefined {
  return staticText(context, node, ' ? ');
}

function shellRun(
  context: SourceContext,
  { arguments: [line, options] }: TSESTree.CallExpression,
  execa: boolean,
): Run | undefined {
  const text = lineOf(context, line);
  const command = text === undefined ? undefined : ofLine(text);
  return command && { command, options, execa };
}

function fileRun(
  context: SourceContext,
  { arguments: [program, second, third] }: TSESTree.CallExpression,
  execa: boolean,
): Run | undefined {
  if (!isGit(staticText(context, program))) {
    return undefined;
  }
  const listless = resolveConstant(context, second)?.type === AST_NODE_TYPES.ObjectExpression;
  return {
    command: ofList(context, listless ? undefined : second),
    options: listless ? second : third,
    execa,
  };
}

function runOf(
  context: SourceContext,
  call: TSESTree.CallExpression,
  method: string,
): Run | undefined {
  const execaShell = EXECA_SHELL_FORMS.has(method);
  if (NODE_SHELL_FORMS.has(method) || execaShell) {
    return shellRun(context, call, execaShell);
  }
  const execaFile = EXECA_FILE_FORMS.has(method);
  return NODE_FILE_FORMS.has(method) || execaFile ? fileRun(context, call, execaFile) : undefined;
}

function leaksEnvironment(context: SourceContext, run: Run): boolean {
  const options = resolveConstant(context, run.options);
  if (options === undefined) {
    return run.command.moved;
  }
  if (
    options.type === AST_NODE_TYPES.ArrowFunctionExpression ||
    options.type === AST_NODE_TYPES.FunctionExpression
  ) {
    return run.command.moved;
  }
  return (
    options.type === AST_NODE_TYPES.ObjectExpression &&
    movesWithInheritedEnvironment(options, {
      moved: run.command.moved,
      execa: run.execa,
      resolve: (node) => resolveConstant(context, node),
    })
  );
}

export const rule: TSESLint.RuleModule<'inherited'> = {
  meta: {
    type: 'problem',
    docs: {
      description: 'Disallow running git in another folder with the inherited git variables',
    },
    schema: [],
    messages: {
      inherited:
        "This runs git in another folder with the inherited environment. Under a git hook, or in any shell that sets GIT_DIR or GIT_INDEX_FILE, git ignores the folder and writes to that repository instead. Pass an env without git's variables, for example the environment with every name that starts with GIT_ removed.",
    },
  },
  create(context) {
    const { text } = context.sourceCode;
    if (!text.includes('git')) {
      return {};
    }
    const relative = path.relative(context.cwd, context.filename).split(path.sep).join('/');
    if (!TEST_CODE.test(relative)) {
      return {};
    }
    const leaks: TSESTree.CallExpression[] = [];
    const temporary = TEMPORARY_FOLDER.test(text);
    return trackedBindings('promisified-imports', (bindings) => ({
      CallExpression(node) {
        const method = calleeMethod(node.callee, bindings());
        const run = method === undefined ? undefined : runOf(context, node, method);
        if (run === undefined) {
          return;
        }
        const { verdict } = run.command;
        const changes = verdict === 'writes' || (verdict === 'unknown' && temporary);
        if (
          changes &&
          leaksEnvironment(context, run) &&
          !cleansEnvironment(context, node, environmentOf(resolveConstant(context, run.options)))
        ) {
          leaks.push(node);
        }
      },
      'Program:exit'() {
        if (leaks.length > 0 && !cleansProcess(context)) {
          for (const node of leaks) {
            context.report({ node, messageId: 'inherited' });
          }
        }
      },
    }));
  },
};
