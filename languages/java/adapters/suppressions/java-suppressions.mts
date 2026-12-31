import { readFileSync } from 'node:fs';
import path from 'node:path';
import { ownFilesOf } from '../../builds/paths/module-path.mts';
import { engineEnvironment } from '../../../../shared/engine/engine-environment.config.mts';
import { engineStepLines } from '../../../../shared/engine/engine-files.mts';
import { readEngineLinesSync } from '../../../../shared/engine/engine-rows.mts';
import { isUnanswered } from '../../../../shared/engine/notices/notice-scope.mts';
import { exceptionRoute } from '../../../../shared/exceptions/rule-names.mts';
import { appendSentence } from '../../../../shared/messages/exception-sentence.mts';
import { hash, occurrenceCounter } from '../../../../shared/rules/finding-parts.mts';
import { projectFilesUnder } from '../../../../shared/project-files/project-files.mts';
import {
  fieldOf,
  numberOr,
  parseJson,
  textOf,
  textsOf,
} from '../../../../shared/values/readers.mts';
import type { InlineFinding, SuppressionTool } from './suppression-types.mts';

export const INLINE_SUPPRESSION_RULE = 'InlineSuppression';
export const INLINE_SUPPRESSIBLE_RULES = ['PMD.SpringDataNativeQuery'];

const COMMAND = 'java-suppressions';
const CHECKS = new URL('../../gradle/errorprone/checks.json', import.meta.url);
const STEP = {
  step: COMMAND,
  tool: 'pmd',
  label: 'PMD',
  unchecked: "nitpicker's check for annotations that silence PMD, SpotBugs or Error Prone",
  advice: 'Install or fix the engine to check them.',
};
const MESSAGE =
  'Do not silence PMD inline: fix the finding. PMD also honors "all", "unused", "serial" and "fallthrough". The one accepted marker is @SuppressWarnings("PMD.SpringDataNativeQuery") on a repository method that needs native SQL.';
export const ERROR_PRONE_MESSAGE =
  'Do not silence Error Prone or NullAway inline: fix the finding (for NullAway, annotate what ' +
  'may be null with @Nullable).';
const SPOTBUGS_MESSAGE = 'Do not silence SpotBugs inline: fix the bug.';
export const INLINE_SUPPRESSION_MESSAGES: Readonly<Record<SuppressionTool, string>> = {
  pmd: MESSAGE,
  spotbugs: SPOTBUGS_MESSAGE,
  errorprone: ERROR_PRONE_MESSAGE,
};

type Row = {
  readonly file: string;
  readonly tool: SuppressionTool;
  readonly line: number;
  readonly found: string;
  readonly key: string;
};

export type Listed = { readonly path: string; readonly display: string };

function toolOf(value: unknown): SuppressionTool {
  const tool = textOf(value);
  return tool === 'spotbugs' || tool === 'errorprone' ? tool : 'pmd';
}

function rowOf(line: unknown): Row {
  return {
    file: textOf(fieldOf(line, 'file')),
    tool: toolOf(fieldOf(line, 'tool')),
    line: numberOr(fieldOf(line, 'line'), 0),
    found: textOf(fieldOf(line, 'found')),
    key: textOf(fieldOf(line, 'key')),
  };
}

function rowsOf(files: readonly Listed[]): readonly Row[] {
  if (files.length === 0) {
    return [];
  }
  const suppressible = textsOf(fieldOf(parseJson(readFileSync(CHECKS, 'utf8')), 'suppressible'));
  const rows = engineStepLines(
    COMMAND,
    {
      lines: [{ suppressible, accepted: INLINE_SUPPRESSIBLE_RULES }, ...files],
      environment: engineEnvironment(),
      step: STEP,
    },
    (out) =>
      [...readEngineLinesSync(out, parseJson)]
        .filter((line) => fieldOf(line, 'tool') !== undefined)
        .map(rowOf),
  );
  return isUnanswered(rows) || rows === undefined ? [] : rows;
}

export function suppressionFindings(files: readonly Listed[]): InlineFinding[] {
  let listing = { file: '', nextOccurrence: occurrenceCounter() };
  return rowsOf(files).map(({ file, tool, line, found, key }) => {
    if (file !== listing.file) {
      listing = { file, nextOccurrence: occurrenceCounter() };
    }
    const route = exceptionRoute({
      rule: `${tool}/${INLINE_SUPPRESSION_RULE}`,
      path: file,
      function: undefined,
      name: undefined,
      key: undefined,
    });
    const occurrence = listing.nextOccurrence(`${tool}\0${key}`);
    return {
      tool,
      rule: INLINE_SUPPRESSION_RULE,
      path: file,
      identity: `${INLINE_SUPPRESSION_RULE}:${hash(key)}${occurrence === 1 ? '' : `#${String(occurrence)}`}`,
      message: appendSentence(`${INLINE_SUPPRESSION_MESSAGES[tool]} Found: ${found}.`, route),
      classification: 'enforceable',
      location: { line },
    };
  });
}

export function readInlineSuppressionFindings(
  projectRoot: string,
  sourceRoots: readonly string[],
): InlineFinding[] {
  const ownFiles = ownFilesOf(projectRoot, sourceRoots);
  return suppressionFindings(
    sourceRoots.flatMap((sourceRoot) =>
      javaFiles(path.join(projectRoot, sourceRoot))
        .filter(ownFiles(sourceRoot))
        .map((file) => ({
          path: path.resolve(file),
          display: path.relative(projectRoot, file).split(path.sep).join('/'),
        })),
    ),
  );
}

function javaFiles(directory: string): string[] {
  return projectFilesUnder(directory)
    .filter((file) => file.endsWith('.java'))
    .sort();
}

export function lineOf(source: string, offset: number): number {
  return source.slice(0, offset).split('\n').length;
}
