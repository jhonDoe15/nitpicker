import { existsSync, readFileSync, statSync } from 'node:fs';
import { decodedText } from '../../../../../../shared/source-text/encoding/marked-text.mts';
import path from 'node:path';
import type TypeScript from 'typescript';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { readLayout } from '../../../../preset/head-policy.mts';
import { runTypedChecks } from '../../../typed-engine/typed-checks.mts';
import { parentOf, typescriptApi } from '../../../typed/typescript-program.mts';
import { validatedProjectFile } from '../../paths.mts';
import { scriptKind } from '../../syntax.mts';
import { isFieldRecord } from '../../typed/engine.mts';
import { type Report, ancestorsOf, callTaking, reportOf } from '../report-nodes.mts';

type Node = TypeScript.Node;

type TypeQuestion = {
  readonly file: string;
  readonly start: number;
  readonly end: number;
  readonly ask: 'promise-context' | 'string-type';
  readonly member?: string;
  readonly call?: { readonly start: number; readonly end: number; readonly index: number };
};

type Asked = { readonly result: number; readonly message: number; readonly question: TypeQuestion };

const ts = typescriptApi();
const CHECK = 'report-types';
const REQUIRE_AWAIT = '@typescript-eslint/require-await';
const TITLE_RULES = new Set(
  ['vitest', 'jest', 'node-test', 'mocha'].map((name) => `${name}/valid-title`),
);
const TITLE_TEXT = 'Title must be a string';

type Asking = { readonly node: Node; readonly member?: string };

function contextualFunction(node: Node): Asking | undefined {
  const found = [node, ...ancestorsOf(node)].find((candidate) => ts.isFunctionLike(candidate));
  if (found === undefined) {
    return undefined;
  }
  if (ts.isArrowFunction(found) || ts.isFunctionExpression(found)) {
    return { node: found };
  }
  const holder = parentOf(found);
  return ts.isMethodDeclaration(found) &&
    ts.isIdentifier(found.name) &&
    holder !== undefined &&
    ts.isObjectLiteralExpression(holder)
    ? { node: holder, member: found.name.text }
    : undefined;
}

function unparenthesized(node: Node): Node {
  const wrapped = [node];
  for (const current of wrapped) {
    const outer = parentOf(current);
    if (outer !== undefined && ts.isParenthesizedExpression(outer)) {
      wrapped.push(outer);
    }
  }
  return wrapped.reduce((_, current) => current, node);
}

function callOf(node: Node, sourceFile: TypeScript.SourceFile): TypeQuestion['call'] {
  const argument = unparenthesized(node);
  const holder = parentOf(argument);
  if (holder === undefined || !(ts.isCallExpression(holder) || ts.isNewExpression(holder))) {
    return undefined;
  }
  const index = (holder.arguments ?? []).findIndex((candidate) => candidate === argument);
  return index < 0 ? undefined : { start: holder.getStart(sourceFile), end: holder.end, index };
}

function titleArgument(node: Node): Node | undefined {
  return [node, ...ancestorsOf(node)].find((candidate) => {
    const call = callTaking(candidate);
    return call !== undefined && call.arguments[0] === candidate;
  });
}

function askingAbout(report: Report): Asking | undefined {
  if (report.ruleId === REQUIRE_AWAIT) {
    return contextualFunction(report.node);
  }
  const asksTitle = TITLE_RULES.has(report.ruleId) && report.text.startsWith(TITLE_TEXT);
  const title = asksTitle ? titleArgument(report.node) : undefined;
  return title === undefined ? undefined : { node: title };
}

function typeQuestion(report: Report): TypeQuestion | undefined {
  const asking = askingAbout(report);
  if (asking === undefined) {
    return undefined;
  }
  const call = report.ruleId === REQUIRE_AWAIT ? callOf(asking.node, report.sourceFile) : undefined;
  return {
    file: report.absolutePath,
    start: asking.node.getStart(report.sourceFile),
    end: asking.node.end,
    ask: report.ruleId === REQUIRE_AWAIT ? 'promise-context' : 'string-type',
    ...(asking.member === undefined ? {} : { member: asking.member }),
    ...(call === undefined ? {} : { call }),
  };
}

function isAsked(message: unknown): boolean {
  const ruleId = fieldOf(message, 'ruleId');
  return ruleId === REQUIRE_AWAIT || (typeof ruleId === 'string' && TITLE_RULES.has(ruleId));
}

function questionsOf(results: readonly unknown[], projectRoot: string): Asked[] {
  return results.flatMap((result, resultIndex) => {
    const messages = fieldOf(result, 'messages');
    const filePath = fieldOf(result, 'filePath');
    if (!Array.isArray(messages) || typeof filePath !== 'string' || !messages.some(isAsked)) {
      return [];
    }
    const file = validatedProjectFile(projectRoot, filePath);
    const text = decodedText(readFileSync(file.canonicalPath));
    const sourceFile = ts.createSourceFile(
      file.relativePath,
      text,
      ts.ScriptTarget.Latest,
      true,
      scriptKind(file.relativePath),
    );
    return messages.flatMap((message: unknown, messageIndex) => {
      const report =
        isFieldRecord(message) && isAsked(message)
          ? reportOf(message, sourceFile, file)
          : undefined;
      const question = report === undefined ? undefined : typeQuestion(report);
      return question === undefined
        ? []
        : [{ result: resultIndex, message: messageIndex, question }];
    });
  });
}

type TypedSeams = {
  readonly layout?: typeof readLayout;
  readonly check?: typeof runTypedChecks;
};

function projectConfig(projectRoot: string, layout: typeof readLayout): string | undefined {
  const root = path.resolve(projectRoot);
  const config = path.join(root, layout().typescriptProject ?? 'tsconfig.json');
  if (!config.startsWith(root + path.sep)) {
    return undefined;
  }
  return existsSync(config) && statSync(config).isFile() ? config : undefined;
}

function droppedReports(
  asked: readonly Asked[],
  projectRoot: string,
  {
    environment,
    layout = readLayout,
    check = runTypedChecks,
  }: TypedSeams & { environment: Environment },
): Set<string> {
  const project = projectConfig(projectRoot, layout);
  if (asked.length === 0 || project === undefined) {
    return new Set();
  }
  const outcome = check({
    project,
    checks: [CHECK],
    inputs: { [CHECK]: { questions: asked.map(({ question }) => question) } },
    environment,
  });
  const answers = fieldOf(fieldOf(outcome.checks, CHECK), 'answers');
  if (!Array.isArray(answers)) {
    return new Set();
  }
  return new Set(
    asked
      .filter((_, index) => answers[index] === true)
      .map(({ result, message }) => `${String(result)}:${String(message)}`),
  );
}

export function withoutTypedFalsePositives(
  value: unknown,
  {
    projectRoot,
    ...seams
  }: TypedSeams & { readonly projectRoot: string; readonly environment: Environment },
): unknown {
  if (!Array.isArray(value)) {
    return value;
  }
  const dropped = droppedReports(questionsOf(value, projectRoot), projectRoot, seams);
  if (dropped.size === 0) {
    return value;
  }
  return value.map((result: unknown, resultIndex) => {
    const messages = fieldOf(result, 'messages');
    return isFieldRecord(result) && Array.isArray(messages)
      ? {
          ...result,
          messages: messages.filter(
            (_, messageIndex) => !dropped.has(`${String(resultIndex)}:${String(messageIndex)}`),
          ),
        }
      : result;
  });
}
