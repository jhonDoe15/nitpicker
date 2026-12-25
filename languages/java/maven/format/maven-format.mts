import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { JAVA_FORMATTERS } from '../../adapters/style/jvm-formatters.mts';
import { skipWithoutJdk, sourceLevel, toolJava } from '../jdk/maven-jdk.mts';
import { FORMAT_SKIPPED } from '../../adapters/reporting/skips/skipped-tools.mts';
import { FORMAT_ERRORS, unreadFormatLines } from '../../adapters/reporting/format-findings.mts';
import { FORMAT_FILES } from '../../adapters/reporting/skips/refuted-formatter.mts';
import { runJava } from '../programs/java-command.mts';
import { JAVAC_EXPORTS, javaFiles } from '../maven-lint.mts';
import { callUntyped } from '../../adapters/typed/java-values.mts';
import { fieldOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { mavenModuleOf } from '../typed/maven-values.mts';
import { walkedRoots } from '../generated/walked-roots.mts';

type FormatOptions = Readonly<Record<string, unknown>> & {
  readonly reportDir: string;
  readonly javaStyle?: string | undefined;
};

export function runFormat(options: FormatOptions): void {
  const module = mavenModuleOf(options['module']);
  const report = path.join(options.reportDir, 'format.txt');
  writeFileSync(path.join(options.reportDir, FORMAT_ERRORS), '');
  writeFileSync(path.join(options.reportDir, FORMAT_FILES), '0');
  const roots = [...textsOf(module['sourceRoots']), ...textsOf(module['testSourceRoots'])];
  const files = textsOf(javaFiles(walkedRoots(module, roots)));
  const formatter: unknown = fieldOf(JAVA_FORMATTERS, options.javaStyle ?? 'google');
  if (files.length === 0 || formatter === undefined) {
    writeFileSync(report, '');
    return;
  }
  const placeholders = { 'format.txt': '' };
  callUntyped(
    skipWithoutJdk,
    { reportDir: options.reportDir, file: FORMAT_SKIPPED, placeholders },
    () => {
      const result = runFormatter(options, { formatter, files });
      writeFileSync(report, textOf(fieldOf(result, 'stdout')));
      writeFileSync(path.join(options.reportDir, FORMAT_FILES), String(files.length));
      const unread = unreadFormatLines(textOf(fieldOf(result, 'stderr')), files);
      writeFileSync(path.join(options.reportDir, FORMAT_ERRORS), (unread ?? []).join('\n'));
    },
  );
}

function runFormatter(
  options: FormatOptions,
  { formatter, files }: { readonly formatter: unknown; readonly files: readonly string[] },
): unknown {
  const module = mavenModuleOf(options['module']);
  const tool = fieldOf(formatter, 'tool');
  const flags = [...textsOf(fieldOf(formatter, 'flags')), ...textsOf(options['formatterFlags'])];
  return callUntyped(runJava, {
    java: callUntyped(toolJava, {
      tool,
      level: callUntyped(sourceLevel, module['compiler']),
      environment: options['environment'],
    }),
    tool,
    classpath: fieldOf(options['tools'], textOf(fieldOf(formatter, 'classpath'))),
    jvmArgs: JAVAC_EXPORTS,
    mainClass: fieldOf(formatter, 'mainClass'),
    args: [...flags, '--dry-run', ...files],
    cwd: module.basedir,
    accept: (run: unknown) =>
      fieldOf(run, 'status') === 0 ||
      unreadFormatLines(textOf(fieldOf(run, 'stderr')), files) !== undefined,
    spawn: options['spawn'],
    timeoutMs: options['timeoutMs'],
  });
}
