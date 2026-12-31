import { existsSync, rmSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runJava } from '../../maven-command.mts';
import { withStyleWorkspace } from './kotlin-style-workspace.mts';
import { kotlinFiles, lintedRoots } from './kotlin-files.mts';
import { EMPTY_SARIF } from '../../results/empty-sarif.mts';
import { relativeTo } from '../../paths/module-paths.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import type { KotlinModule, KotlinOptions, ToolClasspaths } from '../../typed/kotlin-types.mts';
import { underRoot } from '../../../builds/paths/module-path.mts';

type FormatRun = {
  readonly module: KotlinModule;
  readonly tools: ToolClasspaths;
  readonly options: KotlinOptions;
  readonly files: readonly string[];
};
type KtfmtResult = ReturnType<typeof runJava>;
type FormatReport = FormatRun & { readonly reportDir: string };

const KTLINT_FAILURE_CODE = 1;
const KTFMT_ERROR = 'Error formatting';

export function ktlintArguments({
  module,
  report,
  defaultsFile,
}: {
  readonly module: Pick<KotlinModule, 'basedir' | 'kotlin'>;
  readonly report: string;
  readonly defaultsFile?: string | undefined;
}): string[] {
  return [
    '--relative',
    `--reporter=sarif,output=${report}`,
    ...(defaultsFile === undefined ? [] : [`--editorconfig=${defaultsFile}`]),
    ...lintedRoots(module.kotlin).map((root) =>
      underRoot(relativeTo(module.basedir, root), '**/*.kt'),
    ),
  ];
}

export function ktfmtArguments({
  module,
  options,
  files,
}: {
  readonly module: Pick<KotlinModule, 'basedir'>;
  readonly options: Pick<KotlinOptions, 'ktfmtStyle' | 'ktfmtEditorconfig'> & {
    readonly ktfmtMaxWidth?: string | undefined;
  };
  readonly files: readonly string[];
}): string[] {
  return [
    `--${textOf(options.ktfmtStyle)}-style`,
    '--dry-run',
    ...(options.ktfmtMaxWidth === undefined ? [] : [`--max-width=${options.ktfmtMaxWidth}`]),
    ...(options.ktfmtEditorconfig ? ['--enable-editorconfig'] : []),
    ...files.map((file) => relativeTo(module.basedir, file)),
  ];
}

function isWritten(report: string): boolean {
  return existsSync(report) && statSync(report).size > 0;
}

function runKtlint({ module, reportDir, tools, options, files }: FormatReport): void {
  const report = path.join(reportDir, 'ktlint.sarif');
  rmSync(report, { force: true });
  withStyleWorkspace({ module, options, files }, ({ cwd, defaultsFile }) =>
    runJava({
      tool: 'ktlint',
      classpath: tools['ktlint'],
      mainClass: 'com.pinterest.ktlint.Main',
      args: ktlintArguments({ module, report, defaultsFile }),
      cwd,
      spawn: options.spawn,
      timeoutMs: options.timeoutMs,
      accept: ({ status }) => (status ?? 0) <= KTLINT_FAILURE_CODE && isWritten(report),
    }),
  );
}

function ktfmtResult({ module, tools, options, files }: FormatRun): KtfmtResult {
  function run(cwd: string): KtfmtResult {
    return runJava({
      tool: 'ktfmt',
      classpath: tools['ktfmt'],
      mainClass: 'com.facebook.ktfmt.cli.Main',
      args: ktfmtArguments({ module, options, files }),
      cwd,
      spawn: options.spawn,
      timeoutMs: options.timeoutMs,
      accept: ({ status, stderr }) => status === 0 && !stderr.includes(KTFMT_ERROR),
    });
  }
  return options.ktfmtEditorconfig
    ? withStyleWorkspace({ module, options, files }, ({ cwd }) => run(cwd))
    : run(module.basedir);
}

function runKtfmt({ module, reportDir, tools, options, files }: FormatReport): void {
  const { stdout } = ktfmtResult({ module, tools, options, files });
  const changed = stdout
    .split(/\r?\n/u)
    .map((line) => line.trim())
    .filter((line) => line.endsWith('.kt'));
  writeFileSync(
    path.join(reportDir, 'ktfmt.txt'),
    [...new Set(changed)]
      .sort()
      .map((line) => `${line}\n`)
      .join(''),
  );
}

export function runKotlinFormatter({
  module,
  reportDir,
  tools,
  options,
}: Omit<FormatReport, 'files'>): void {
  writeFileSync(path.join(reportDir, 'ktlint.sarif'), EMPTY_SARIF);
  writeFileSync(path.join(reportDir, 'ktfmt.txt'), '');
  const files = kotlinFiles(lintedRoots(module.kotlin));
  if (files.length === 0) {
    return;
  }
  if (options.formatter === 'ktlint') {
    runKtlint({ module, reportDir, tools, options, files });
  } else if (options.formatter === 'ktfmt') {
    runKtfmt({ module, reportDir, tools, options, files });
  }
}
