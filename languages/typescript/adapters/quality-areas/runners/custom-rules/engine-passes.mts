import { closeSync, openSync, readFileSync, writeSync } from 'node:fs';
import path from 'node:path';
import {
  engineFindingOf,
  readEngineFindings,
  type EngineFinding,
} from '../../../../../../shared/engine/engine-rows.mts';
import { runEngineSync } from '../../../../../../shared/engine/engine-run.mts';
import { parsedJsonc } from '../../../../../../shared/jsonc/jsonc.mts';
import { projectFilePaths } from '../../../../../../shared/project-files/project-files.mts';
import { fieldOf, listOf, textsOf } from '../../../../../../shared/values/readers.mts';
import { CUSTOM_PREFIX } from './findings.mts';
import type { RuleHeader } from './rule-list.mts';
import { javaReport } from '../../../../../../shared/engine/report/engine-report.mts';

/** One engine pass over some of the project's files with the rules of its languages. */
export type Pass = {
  readonly binary: string;
  readonly projectRoot: string;
  readonly directory: string;
  /** The rule files and folders, as absolute paths. */
  readonly ruleSources: readonly string[];
  readonly rules: readonly RuleHeader[];
};

/** The row the custom rules give a Java file the grammar cannot read, as the TypeScript pass gives `!parse`. */
export const UNREAD_JAVA_RULE = '!parse';

const SKIPPED_JAVA_FOLDERS = new Set(['build', 'target', 'out', 'bin']);

function idsOf(rules: readonly RuleHeader[]): string {
  return rules.map(({ id }) => `${CUSTOM_PREFIX}${id}`).join(',');
}

function ruleArguments(ruleSources: readonly string[]): string[] {
  return ruleSources.flatMap((source) => ['--custom-rules', source]);
}

function writeLines(
  list: string,
  files: readonly string[],
  lineOf: (file: string) => string,
): void {
  const descriptor = openSync(list, 'w');
  try {
    for (const file of files) {
      writeSync(descriptor, `${lineOf(file)}\n`);
    }
  } finally {
    closeSync(descriptor);
  }
}

function failed(stderr: string): Error {
  return new Error(`nitpicker-engine failed on the custom rules: ${stderr.trim()}`);
}

/** The `typescript` and `javascript` rules on the project's code files, in the `typescript-lint` pass. */
export function typescriptRows(pass: Pass, listFiles: () => readonly string[]): EngineFinding[] {
  const files = pass.rules.length === 0 ? [] : listFiles();
  if (files.length === 0) {
    return [];
  }
  const list = path.join(pass.directory, 'files.tsv');
  const out = path.join(pass.directory, 'findings.json');
  writeLines(list, files, (file) => `${path.join(pass.projectRoot, file)}\t${file}`);
  const run = runEngineSync(
    ['typescript-lint', '--files', list, ...ruleArguments(pass.ruleSources)].concat([
      '--rules',
      idsOf(pass.rules),
      '--out',
      out,
    ]),
    { binary: pass.binary, cwd: pass.projectRoot },
  );
  if (run.status !== 0) {
    throw failed(run.stderr);
  }
  return readEngineFindings(out);
}

function isSkippedFolder(folders: readonly string[]): boolean {
  const sources = folders.indexOf('src');
  return folders.some(
    (folder, index) =>
      folder.startsWith('.') ||
      folder === 'node_modules' ||
      ((sources === -1 || index < sources) && SKIPPED_JAVA_FOLDERS.has(folder)),
  );
}

/** The project's Java sources: tracked and untracked, not ignored, outside dependency and build output folders. */
export function javaFiles(projectRoot: string): string[] {
  function skipDirectory(directory: string): boolean {
    return isSkippedFolder(path.relative(projectRoot, directory).split(path.sep));
  }
  return projectFilePaths(projectRoot, { skipDirectory })
    .filter((file) => file.endsWith('.java') && !isSkippedFolder(file.split('/').slice(0, -1)))
    .sort();
}

/**
 * The `java` rules on the project's Java files, in the engine's Java pass on PMD 7's tree. The pass gets no
 * classpath, so only JDK and source types resolve; files the grammar cannot read come back as `!parse` rows.
 */
export function javaRows(pass: Pass): EngineFinding[] {
  const files = pass.rules.length === 0 ? [] : javaFiles(pass.projectRoot);
  if (files.length === 0) {
    return [];
  }
  const list = path.join(pass.directory, 'java-files.txt');
  const out = path.join(pass.directory, 'java-report.json');
  writeLines(list, files, (file) => file);
  const run = runEngineSync(
    ['--files', list, ...ruleArguments(pass.ruleSources), '--rules', idsOf(pass.rules)].concat([
      '--out',
      out,
    ]),
    { binary: pass.binary, cwd: pass.projectRoot },
  );
  if (run.status !== 0) {
    throw failed(run.stderr);
  }
  const parsed = parsedJsonc(readFileSync(out, 'utf8'));
  if (parsed.kind !== 'json') {
    throw failed(`unreadable Java report: ${parsed.reason}`);
  }
  const report = javaReport(parsed.value);
  const unread = textsOf(fieldOf(report, 'syntaxErrorFiles')).map((file) => ({
    file,
    rule: UNREAD_JAVA_RULE,
    line: 1,
    column: 1,
    message: 'the Java grammar cannot read the whole file',
  }));
  const findings = listOf(fieldOf(report, 'findings')).map(engineFindingOf);
  const unreadFiles = new Set(unread.map((row) => row.file));
  return [...findings.filter(({ file }) => !unreadFiles.has(file)), ...unread];
}
