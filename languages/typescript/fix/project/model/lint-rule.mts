import { appendFileSync, mkdtempSync, rmSync } from 'node:fs';
import path from 'node:path';
import { Linter } from 'eslint';
import * as typescriptParser from '@typescript-eslint/parser';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { replayEngineFindingsFrom } from '../../../../../shared/engine/engine-findings-file.mts';
import {
  type EngineFinding,
  isParseFailure,
  readEngineFindings,
} from '../../../../../shared/engine/engine-rows.mts';
import { runEngineSync } from '../../../../../shared/engine/engine-run.mts';
import {
  noteFailedEngine,
  noteMissingEngine,
} from '../../../../../shared/engine/notices/notice-scope.mts';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { messageIdResolver } from '../../../adapters/oxlint/oxlint-translation.mts';
import { writtenReplay } from '../../../adapters/oxlint/run/replay/node-replay.mts';
import { LINT_COMMAND } from '../../../adapters/oxlint/run/typed-sessions/lint-step.mts';
import { typesSource } from '../../../adapters/oxlint/run/typed-sessions/types-source.mts';
import { withTypescript7Config } from '../../../adapters/typecheck/removed-options/typescript7-config.mts';
import {
  conditionsHold,
  engineRuleName,
  engineSettings,
} from '../../../preset/eslint-plugin/engine/engine-requests.mts';
import { nitpickerRules } from '../../../preset/eslint-plugin/index.mts';
import { linkFixTsconfig } from '../../eslint-loop/fix-tsconfig.mts';
import type { Layout } from '../../typed/fix-views.mts';
import type { LintMessage, Project } from '../typed/project-types.mts';

export type LintSettings = {
  readonly ruleId: string;
  readonly options?: readonly unknown[];
  readonly typesFor?: Layout | undefined;
};

type RuleLint = { readonly id: string; readonly setting: readonly unknown[] };

const FIX_STEP = {
  step: 'typescript-fix',
  tool: 'eslint',
  label: 'ESLint',
  unchecked: 'The project-wide fixes of lint findings',
};

function offsetOf(text: string, line: number, column: number): number {
  const starts = [0, ...Array.from(text.matchAll(/\n/gu), (match) => match.index + 1)];
  return Number(starts[line - 1]) + column - 1;
}

function configFor({ id, setting }: RuleLint): Linter.Config[] {
  return [
    {
      files: ['**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}'],
      languageOptions: { parser: typescriptParser, sourceType: 'module', ecmaVersion: 'latest' },
      linterOptions: { reportUnusedDisableDirectives: 'off' },
      plugins: { nitpicker: nitpickerRules },
      rules: { [id]: ['error', ...setting.slice(1)] },
    },
  ];
}

type SourceFile = { readonly name: string; readonly text: string };

function readFile(project: Project, name: string): SourceFile[] {
  const text = project.read(name);
  return text === undefined ? [] : [{ name, text }];
}

function listedFile(project: Project, name: string, { id, setting }: RuleLint): string {
  const filename = project.absolute(name);
  const settings = engineSettings({
    rules: { [id]: setting },
    filename,
    chosen: new Set([id]),
    project: { root: project.projectRoot, environment: process.env },
  });
  return [filename, name, ...settings].join('\t');
}

function withTypes<Result>(
  { projectRoot }: Project,
  layout: Layout | undefined,
  run: (types: readonly string[]) => Result,
): Result {
  if (layout === undefined) {
    return run([]);
  }
  const linked = linkFixTsconfig(projectRoot, layout);
  try {
    const types = typesSource({
      projectRoot,
      projectConfigPath: linked.targetPath,
      environment: process.env,
    });
    return types === undefined
      ? run([])
      : withTypescript7Config(types.project, (config) =>
          run(['--compiler', types.compiler, '--project', config]),
        );
  } finally {
    linked.remove();
  }
}

function engineRows(
  directory: string,
  { id }: RuleLint,
  { lines, types }: { readonly lines: readonly string[]; readonly types: readonly string[] },
): EngineFinding[] {
  const binary = findEngine(process.env);
  if (binary === undefined) {
    noteMissingEngine(FIX_STEP);
    return [];
  }
  const list = path.join(directory, 'files.tsv');
  const out = path.join(directory, 'findings.json');
  for (const line of lines) {
    appendFileSync(list, `${line}\n`);
  }
  const run = runEngineSync(
    [LINT_COMMAND, '--files', list, '--rules', engineRuleName(id), ...types, '--out', out],
    { binary },
  );
  if (run.status !== 0) {
    noteFailedEngine(FIX_STEP, LINT_COMMAND, run);
    return [];
  }
  return readEngineFindings(out).filter((row) => !isParseFailure(row));
}

function messagesOf(project: Project, { name, text }: SourceFile, lint: RuleLint): LintMessage[] {
  const messages = nitpickerRules.rules[lint.id.replace('nitpicker/', '')]?.meta?.messages;
  const messageIdOf = messageIdResolver({ [lint.id]: messages });
  return new Linter({ cwd: project.projectRoot })
    .verify(text, configFor(lint), { filename: project.absolute(name) })
    .filter((message) => message.ruleId === lint.id)
    .map((message) => ({
      messageId: messageIdOf(lint.id, message.message),
      message: message.message,
      line: message.line,
      start: offsetOf(text, message.line, message.column),
      end:
        message.endLine === undefined || message.endColumn === undefined
          ? undefined
          : offsetOf(text, message.endLine, message.endColumn),
    }));
}

/** What one rule of nitpicker reports on files of the project, without the findings an inline comment allows. */
export function lintRule(
  project: Project,
  names: readonly string[],
  { ruleId, options = [], typesFor }: LintSettings,
): ReadonlyMap<string, readonly LintMessage[]> {
  const lint = { id: `nitpicker/${ruleId}`, setting: ['error', ...options] };
  const files = names.flatMap((name) => readFile(project, name));
  if (files.length === 0) {
    return new Map();
  }
  const directory = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-fix-lint-'));
  try {
    const lines = files.map(({ name }) => listedFile(project, name, lint));
    const findings = withTypes(project, typesFor, (types) =>
      engineRows(directory, lint, { lines, types }),
    );
    const replay = path.join(directory, 'replay.jsonl');
    const sections = {
      file: [],
      ownFile: files.map(({ name }) => name),
      rule: [lint.id],
      typedFile: [],
      typedRule: [],
    };
    writtenReplay(replay, { findings, sections }, conditionsHold);
    replayEngineFindingsFrom(replay);
    return new Map(files.map((file) => [file.name, messagesOf(project, file, lint)]));
  } finally {
    replayEngineFindingsFrom(undefined);
    rmSync(directory, { recursive: true, force: true });
  }
}
