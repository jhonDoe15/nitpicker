import type { ExecuteFixCommand } from '../../../../core/fix/tool-steps/commands/fix-command.mts';
import { fixerError, fixSpawn } from '../../../../core/fix/tool-steps/commands/fix-command.mts';
import { formatNotes } from '../../../../core/fix/tool-steps/fix-notes.mts';
import {
  rewriteFormatted,
  type RewriteOptions,
} from '../../../../core/fix/tool-steps/format-rewrite.mts';
import { toolPrecedenceOf } from '../../../../core/fix/tool-steps/tool-precedence.mts';
import type { FixFile, FixStep, FixWriter, Tools } from '../../../../core/fix/typed/fix-types.mts';
import type { NitpickerConfig } from '../../../../shared/values/config-types.mts';
import type { JavaPolicy } from '../../adapters/typed/java-values.mts';
import {
  type Conventions,
  textConventions,
} from '../../adapters/kotlin/style/kotlin-style-files.mts';
import type { KotlinTools } from '../../adapters/kotlin/typed/kotlin-tool-types.mts';
import { formatterVersion, JAVA_FORMATTERS } from '../../adapters/style/jvm-formatters.mts';
import { kotlinStyleFile, resolveKotlinTools } from '../../adapters/kotlin/kotlin-tools.mts';
import {
  javaFormatterFlags,
  javaFormatterSettings,
  javaStyle,
  javaStyleVoted,
} from '../../adapters/style/java-style.mts';
import { type PinnedTools, readPinnedTools } from '../../catalog/java-build.mts';
import { formatterJava } from '../../maven/jdk/maven-jdk.mts';
import { fieldOf, optionalText } from '../../../../shared/values/readers.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import { type Classpaths, resolveToolClasspaths } from '../tools/tool-classpath.mts';
import type { FormatterPlan } from './formatter-run.mts';
import { javaFormat, javaFormatterPlan, unlessRefuted } from './java-format.mts';
import { kotlinFormat, kotlinFormatterPlan } from './kotlin-format.mts';

export type FormatSettings = {
  readonly projectRoot: string;
  readonly repositoryRoot: string;
  readonly headPolicy: JavaPolicy & { readonly tools?: Tools };
  readonly config: NitpickerConfig;
  readonly writer: FixWriter;
  readonly allFiles: boolean;
  readonly selectedRules: readonly string[];
  readonly environment?: Environment | undefined;
  readonly executeFixCommand: ExecuteFixCommand;
};
type FormatStep = {
  readonly files: readonly FixFile[];
  readonly plan: FormatterPlan;
  readonly touchedLinesOnly: boolean;
  readonly formatWith: (classpaths: Classpaths) => RewriteOptions['format'];
  readonly refuted?: () => readonly string[];
};
type RewriteScope = Pick<
  RewriteOptions,
  'projectRoot' | 'repositoryRoot' | 'mergeBaseSha' | 'writer' | 'allFiles'
>;
type Planned = FixStep & { readonly step: FormatStep | undefined };

const JAVA_FILE = /\.java$/u;
const KOTLIN_FILE = /\.kt$/u;
const FORMATTER = 'formatter';
const KTFMT_RULE = 'ktfmt/format';
const NO_JAVA_FORMATTER =
  'No Java formatter runs for this project (conventions "java.formatter" is "none"), so Java files were not rewritten: pin "conventions.java.formatter" to "google" or "palantir" in nitpicker.config.json to format them';
const BUILD_JAVA_FORMATTER =
  'The build enforces Spring Java Format (conventions "java.formatter" is "spring"), which nitpicker does not run, so Java files were not rewritten: run its apply goal or format task';
const NO_KOTLIN_FORMATTER =
  'No Kotlin formatter found, so Kotlin files were not rewritten: set "kotlin.formatter" to "ktlint" or "ktfmt" in nitpicker.config.json to format them';

function javaStep(
  settings: FormatSettings,
  files: readonly FixFile[],
  pinned: PinnedTools,
): FormatStep | string {
  const { headPolicy, executeFixCommand } = settings;
  const { conventions } = headPolicy;
  const style = javaStyle(conventions);
  const version = javaFormatterSettings(conventions).version;
  const plan = javaFormatterPlan(style, pinned, version);
  if (plan === undefined) {
    return style === 'spring' ? BUILD_JAVA_FORMATTER : NO_JAVA_FORMATTER;
  }
  const refuted: { notes?: () => readonly string[] } = {};
  const voted = settings.allFiles && javaStyleVoted(headPolicy['votedConventions']);
  return {
    files,
    plan,
    touchedLinesOnly: false,
    refuted: () => refuted.notes?.() ?? [],
    formatWith: (classpaths: Classpaths) => {
      const format = javaFormat({
        style,
        flags: javaFormatterFlags(conventions),
        classpath: classpaths['java-format'],
        java: formatterJava({
          tool: plan.label,
          spawn: fixSpawn({ operation: 'java-probe', executeFixCommand }),
          environment: { ...settings.environment },
        }),
        version: formatterVersion(style, pinned, version),
        environment: settings.environment,
        executeFixCommand,
      });
      if (!voted) {
        return format;
      }
      const checked = unlessRefuted(format, plan.label);
      refuted.notes = checked.notes;
      return checked.format;
    },
  };
}

function conventionsOf({ headPolicy }: FormatSettings): Conventions {
  return textConventions(headPolicy.conventions);
}

function kotlinTools(settings: FormatSettings): KotlinTools {
  const { projectRoot, headPolicy, config } = settings;
  return resolveKotlinTools(projectRoot, {
    formatter: optionalText(
      fieldOf(headPolicy['kotlin'], FORMATTER) ?? fieldOf(config.kotlin, FORMATTER),
    ),
    detektConfig: config.kotlin?.detektConfig,
    conventions: conventionsOf(settings),
    policyRoot: projectRoot,
    toolPrecedence: toolPrecedenceOf(headPolicy.tools),
  });
}

function namesJavaFormatter({ headPolicy, selectedRules }: FormatSettings): boolean {
  const formatter = JAVA_FORMATTERS[javaStyle(headPolicy.conventions)];
  return formatter !== undefined && selectedRules.includes(`${formatter.tool}/format`);
}

function runsKtfmtOrFails(settings: FormatSettings): boolean {
  try {
    return kotlinTools(settings).formatter === 'ktfmt';
  } catch {
    return true;
  }
}

function namesKotlinFormatter(settings: FormatSettings, files: readonly FixFile[]): boolean {
  return (
    settings.selectedRules.includes(KTFMT_RULE) &&
    files.some(({ path: name }) => KOTLIN_FILE.test(name)) &&
    runsKtfmtOrFails(settings)
  );
}

export function namedFormatterFiles(
  settings: FormatSettings,
  files: readonly FixFile[],
): readonly FixFile[] {
  const patterns = [
    ...(namesJavaFormatter(settings) ? [JAVA_FILE] : []),
    ...(namesKotlinFormatter(settings, files) ? [KOTLIN_FILE] : []),
  ];
  return files.filter(({ path: name }) => patterns.some((pattern) => pattern.test(name)));
}

function kotlinStep(
  settings: FormatSettings,
  files: readonly FixFile[],
  pinned: PinnedTools,
): FormatStep | string {
  const tools = kotlinTools(settings);
  const { formatter } = tools;
  const plan = kotlinFormatterPlan(formatter, pinned);
  const style = kotlinStyleFile(tools, conventionsOf(settings));
  if (plan === undefined) {
    return NO_KOTLIN_FORMATTER;
  }
  return {
    files,
    plan,
    touchedLinesOnly: formatter === 'ktlint',
    formatWith: (classpaths: Classpaths) =>
      kotlinFormat({
        formatter,
        tools,
        style,
        classpath: classpaths[formatter],
        executeFixCommand: settings.executeFixCommand,
      }),
  };
}

function fixerErrors(tool: string, error: unknown): FixStep {
  return { toolErrors: [fixerError(tool, error)], notes: [] };
}

function planned(tool: string, build: () => FormatStep | string): Planned {
  try {
    const built = build();
    return typeof built === 'string'
      ? { toolErrors: [], notes: [built], step: undefined }
      : { toolErrors: [], notes: [], step: built };
  } catch (error) {
    return { ...fixerErrors(tool, error), step: undefined };
  }
}

function plannedSteps(settings: FormatSettings, files: readonly FixFile[]): Planned[] {
  const pinned = readPinnedTools();
  const javaFiles = files.filter(({ path: name }) => JAVA_FILE.test(name));
  const kotlinFiles = files.filter(({ path: name }) => KOTLIN_FILE.test(name));
  return [
    ...(javaFiles.length === 0
      ? []
      : [planned('java-format-fix', () => javaStep(settings, javaFiles, pinned))]),
    ...(kotlinFiles.length === 0
      ? []
      : [planned('kotlin-format-fix', () => kotlinStep(settings, kotlinFiles, pinned))]),
  ];
}

function applyStep(step: FormatStep, classpaths: Classpaths, scope: RewriteScope): FixStep {
  try {
    const rewritten = rewriteFormatted({
      ...scope,
      files: step.files,
      format: step.formatWith(classpaths),
      ...(step.touchedLinesOnly ? { touchedLinesOnly: true } : {}),
      keepLineEndings: true,
      tool: step.plan.label,
    });
    const notes = formatNotes(step.plan.label, rewritten);
    return { toolErrors: [], notes: [...notes, ...(step.refuted?.() ?? [])] };
  } catch (error) {
    return fixerErrors(step.plan.operation, error);
  }
}

function rewriteScope(settings: FormatSettings, mergeBaseSha: string | undefined): RewriteScope {
  const { projectRoot, repositoryRoot, writer, allFiles } = settings;
  return { projectRoot, repositoryRoot, mergeBaseSha, writer, allFiles };
}

function classpathsFor(settings: FormatSettings, active: readonly FormatStep[]): Classpaths {
  return active.length === 0
    ? {}
    : resolveToolClasspaths({
        projectRoot: settings.projectRoot,
        buildTool: optionalText(fieldOf(settings.config.java, 'buildTool')),
        environment: settings.environment,
        executeFixCommand: settings.executeFixCommand,
        tools: Object.fromEntries(active.flatMap(({ plan }) => Object.entries(plan.tools))),
      });
}

export function formatSteps(
  settings: FormatSettings,
  files: readonly FixFile[],
  mergeBaseSha: string | undefined,
): FixStep[] {
  const steps = plannedSteps(settings, files);
  const unplanned = steps.filter(({ step }) => step === undefined);
  const active = steps.flatMap(({ step }) => (step === undefined ? [] : [step]));
  let classpaths: Classpaths;
  try {
    classpaths = classpathsFor(settings, active);
  } catch (error) {
    return [...unplanned, fixerErrors('fix-tools', error)];
  }
  const scope = rewriteScope(settings, mergeBaseSha);
  return [...unplanned, ...active.map((step) => applyStep(step, classpaths, scope))];
}
