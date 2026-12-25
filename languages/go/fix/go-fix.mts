import { fixSpawn, attemptFixStep } from '../../../core/fix/tool-steps/commands/fix-command.mts';
import { toolPrecedenceOf } from '../../../core/fix/tool-steps/tool-precedence.mts';
import { failure, run } from '../adapters/execution/go-process.mts';
import { formatterCommand } from '../adapters/formatting/go-format.mts';
import { createGoContext } from '../adapters/go-steps.mts';
import {
  collectFixFiles,
  excludedBy,
  readBytes,
  rewrittenPaths,
} from '../../../core/fix/tool-steps/fix-files.mts';
import { containedPath } from '../../../core/fix/tool-steps/paths/contained-path.mts';
import { formatNotes, linkNote } from '../../../core/fix/tool-steps/fix-notes.mts';
import { rewriteFormatted } from '../../../core/fix/tool-steps/format-rewrite.mts';
import { inCheckedModule } from './checked-files.mts';
import { isGeneratedGo } from '../adapters/structure/go-generated.mts';
import { fieldOf, fieldsOf, textsOf } from '../../../shared/values/readers.mts';
import type { Environment } from '../../../shared/processes/environment.mts';
import type { FixFile, FixOutcome, FixSettings } from '../../../core/fix/typed/fix-types.mts';
import type { GoContext, Spawn } from '../adapters/go-types.mts';

type GoFixSettings = FixSettings & { readonly spawnEnvironment?: Environment | undefined };
type FormatCommand = { formatter: string; command: readonly string[] };

const GO_FILE = /\.go$/u;
const FIX_TOOL = 'go-format-fix';
const ORDER = ['gofmt', 'goimports', 'gofumpt'];
const SYNTAX_ERROR = /^<standard input>:\d+:\d+: /mu;
const SYNTAX_STATUS = 2;

function precedenceTools(headPolicy: unknown): Record<string, { readonly precedence?: string[] }> {
  return Object.fromEntries(
    Object.entries(fieldsOf(fieldOf(headPolicy, 'tools'))).map(([tool, settings]) => {
      const precedence = fieldOf(settings, 'precedence');
      return [tool, Array.isArray(precedence) ? { precedence: textsOf(precedence) } : {}];
    }),
  );
}

function isSpawn(value: unknown): value is Spawn {
  return typeof value === 'function';
}

function goSpawn(executeFixCommand: FixSettings['executeFixCommand']): Spawn {
  const spawn = fixSpawn({ operation: FIX_TOOL, executeFixCommand });
  if (!isSpawn(spawn)) {
    throw new TypeError('fixSpawn did not return a spawn function');
  }
  return spawn;
}

function fixContext({
  projectRoot,
  config,
  headPolicy,
  executeFixCommand,
  spawnEnvironment,
}: GoFixSettings): GoContext {
  return createGoContext({
    projectRoot,
    reportRoot: '',
    settings: fieldsOf(fieldOf(config, 'go')),
    policy: {
      toolPrecedence: toolPrecedenceOf(precedenceTools(headPolicy)),
      exclude: textsOf(fieldOf(headPolicy, 'exclude')),
    },
    spawn: goSpawn(executeFixCommand),
    environment: spawnEnvironment ?? {},
  });
}

function formattedOnce(context: GoContext, command: readonly string[], { text }: { text: string }) {
  const result = run(context, command, {
    rule: 'go-format-failed',
    accepted: [0, SYNTAX_STATUS],
    input: text,
  });
  if (result.status === 0) {
    return result.stdout;
  }
  if (SYNTAX_ERROR.test(result.stderr ?? '')) {
    return undefined;
  }
  throw failure({ command, result, rule: 'go-format-failed' });
}

function sourceOptions(formatter: string, file: string) {
  return formatter === 'goimports' ? ['-srcdir', file] : [];
}

function formattedBy(
  context: GoContext,
  commands: readonly FormatCommand[],
  { file, source }: { file: string; source: string },
) {
  const target = containedPath(context.projectRoot, file);
  return commands.reduce<string | undefined>(
    (text, { formatter, command }) =>
      text === undefined
        ? undefined
        : formattedOnce(context, [...command, ...sourceOptions(formatter, target)], { text }),
    source,
  );
}

function goFormatter(context: GoContext, formatters: readonly string[]) {
  const commands = formatters.map((formatter) => ({
    formatter,
    command: formatterCommand(context, formatter),
  }));
  return function format(sources: Iterable<readonly [string, string]>) {
    const formatted = new Map<string, string>();
    const unformattable: string[] = [];
    for (const [file, source] of sources) {
      const text = formattedBy(context, commands, { file, source });
      if (text === undefined) {
        unformattable.push(file);
      } else {
        formatted.set(file, text);
      }
    }
    return { formatted, unformattable };
  };
}

function selectedFormatters({ selectedRules }: GoFixSettings): string[] {
  return selectedRules.length === 0
    ? ORDER
    : ORDER.filter((name) => selectedRules.includes(`${name}/format`));
}

function formatChanged(
  settings: GoFixSettings,
  files: readonly FixFile[],
  mergeBaseSha: string | undefined,
) {
  const context = fixContext(settings);
  const formatters = selectedFormatters(settings).filter((name) =>
    context.formatting.formatters.includes(name),
  );
  const label = formatters.join(' and ');
  const outcome = rewriteFormatted({
    projectRoot: settings.projectRoot,
    repositoryRoot: settings.repositoryRoot,
    mergeBaseSha,
    files,
    keepLineEndings: false,
    allFiles: settings.allFiles,
    format: goFormatter(context, formatters),
    writer: settings.writer,
    tool: label,
  });
  return formatNotes(label, outcome);
}

export function fixGo(settings: GoFixSettings): FixOutcome {
  const { repositoryRoot, projectRoot, baseRef, scope, allFiles, headPolicy = {} } = settings;
  if (selectedFormatters(settings).length === 0) {
    return { fixedFiles: [], toolErrors: [], notes: [] };
  }
  const excluded = excludedBy(textsOf(fieldOf(headPolicy, 'exclude')));
  const isChecked = inCheckedModule(projectRoot);
  const { comparison, files, links } = collectFixFiles({
    repositoryRoot,
    projectRoot,
    baseRef,
    scope,
    allFiles,
    accepts: (name: string) => GO_FILE.test(name) && !excluded(name) && isChecked(name),
  });
  const handwritten = files.filter(({ path: name }) => !isGeneratedGo(projectRoot, name));
  if (handwritten.length === 0) {
    return { fixedFiles: [], toolErrors: [], notes: linkNote(links) };
  }
  const before = readBytes(projectRoot, handwritten);
  const { toolErrors, notes } = attemptFixStep(FIX_TOOL, () =>
    formatChanged({ ...settings, headPolicy }, handwritten, comparison.mergeBaseSha),
  );
  return {
    fixedFiles: rewrittenPaths(projectRoot, handwritten, before),
    toolErrors,
    notes: [...notes, ...linkNote(links)],
  };
}
