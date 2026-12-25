import { realpathSync } from 'node:fs';
import type { FixFile } from '../../../core/fix/typed/fix-types.mts';
import {
  changedFiles,
  readBytes,
  splitByEncoding,
} from '../../../core/fix/tool-steps/fix-files.mts';
import { formatNotes } from '../../../core/fix/tool-steps/fix-notes.mts';
import { rewriteFormatted } from '../../../core/fix/tool-steps/format-rewrite.mts';
import { withFixedLineEndingsOf } from '../../../core/fix/tool-steps/rewrite/line-endings.mts';
import { writeTexts } from '../../../core/fix/engine/write-texts.mts';
import type { ToolContext } from '../adapters/typed/context/tool-context-types.mts';
import type { FormatterInfo, RunSettings, StepInput } from './typed/python-fix-types.mts';
import { failure } from '../adapters/execution/processes/python-process.mts';
import { normalizeReportPath } from '../../../shared/ingest/report-records.mts';
import { onlyUnparsableFiles, unformattedFiles } from '../adapters/python-tools.mts';
import {
  FORMAT_FAILURE_STATUS,
  formatStdinCommand,
  lintFixCommands,
  reviewFixCommands,
} from './python-fix-commands.mts';
import { reviewCodesSelected, selectedRuffCodes } from '../catalog/rules/review-rules.mts';
import type { commandRunner } from './python-fix-session.mts';

type Run = ReturnType<typeof commandRunner>;
type FormatResult = { formatted: Map<string, string>; unformattable: string[] };

const JUPYTER_MISSING = 'Jupyter dependencies are not installed';
const FORMATTERS: Record<string, FormatterInfo> = {
  ruff: { operation: 'ruff-format-fix', label: 'ruff format', rule: 'ruff-format/format' },
  black: { operation: 'black-fix', label: 'black', rule: 'black/format' },
};

export function formatterOf(formatter: string): FormatterInfo {
  return FORMATTERS[formatter] ?? { operation: '', label: '', rule: '' };
}

function notebookNote(skipped: Set<string>): string[] {
  return skipped.size === 0
    ? []
    : [
        `black left ${[...skipped].join(', ')} as is: Black formats notebooks only with its jupyter extra (black[jupyter]) installed`,
      ];
}

function stdinFormatter(
  context: ToolContext,
  run: Run,
  skipped: Set<string>,
): (sources: Map<string, string>) => FormatResult {
  const { formatter } = context.project;
  const { operation } = formatterOf(formatter);
  return function format(sources: Map<string, string>): FormatResult {
    const formatted = new Map<string, string>();
    const unformattable: string[] = [];
    for (const [file, source] of sources) {
      const command = formatStdinCommand(context, file);
      const result = run({
        operation,
        command,
        acceptedStatuses: [0, Number(FORMAT_FAILURE_STATUS[formatter])],
        input: source,
      });
      if (result.status === 0 && result.stderr.includes(JUPYTER_MISSING)) {
        skipped.add(file);
      } else if (result.status === 0) {
        formatted.set(file, result.stdout);
      } else if (onlyUnparsableFiles(formatter, result)) {
        unformattable.push(file);
      } else {
        throw new Error(`${operation} failed: ${failure({ context, command, result }).message}`);
      }
    }
    return { formatted, unformattable };
  };
}

function lintCommands(
  context: ToolContext,
  selectedRules: readonly string[],
): (name: string) => string[][] {
  const safe = lintFixCommands(context, selectedRuffCodes(selectedRules));
  const review = reviewCodesSelected(selectedRules);
  const reviewCommand = review.length === 0 ? undefined : reviewFixCommands(context, review);
  return (name: string) =>
    reviewCommand === undefined ? [safe(name)] : [safe(name), reviewCommand(name)];
}

export function lintStep({ context, run, projectRoot, files, selectedRules, writer }: StepInput): {
  written: string[];
  notes: string[];
} {
  const decodable = splitByEncoding(projectRoot, files).files;
  const before = readBytes(projectRoot, decodable);
  const codes = selectedRuffCodes(selectedRules);
  if (decodable.length === 0 || (selectedRules.length > 0 && codes.length === 0)) {
    return { written: [], notes: [] };
  }
  const commandsFor = lintCommands(context, selectedRules);
  const planned = decodable.flatMap(({ path: name }) => {
    const original = String(before.get(name));
    let source = original;
    for (const command of commandsFor(name)) {
      const result = run({
        operation: 'ruff-fix',
        command,
        acceptedStatuses: [0, 1],
        input: source,
      });
      source = result.status === 0 ? source : withFixedLineEndingsOf(source, result.stdout);
    }
    return source === original ? [] : [{ name, bytes: before.get(name), text: source }];
  });
  const { written, changedMeanwhile, unwritable } = writeTexts(writer, planned, 'ruff check --fix');
  return {
    written,
    notes: formatNotes('ruff check --fix', {
      rewritten: written,
      changedMeanwhile,
      unwritable,
      keptAsIs: [],
      unformattable: [],
    }),
  };
}

export function formatStep({ context, run, settings, files, mergeBaseSha }: StepInput): string[] {
  const { repositoryRoot, projectRoot } = settings;
  const skipped = new Set<string>();
  const outcome = rewriteFormatted({
    projectRoot,
    repositoryRoot,
    mergeBaseSha,
    files,
    format: stdinFormatter(context, run, skipped),
    writer: settings.writer,
    keepLineEndings: true,
    allFiles: settings.allFiles,
    tool: formatterOf(context.project.formatter).label,
  });
  return [
    ...formatNotes(formatterOf(context.project.formatter).label, outcome),
    ...notebookNote(skipped),
  ];
}

function reportedFiles(context: ToolContext, files: readonly FixFile[]): readonly FixFile[] {
  const roots = [context.projectRoot, realpathSync(context.projectRoot)];
  const reported = new Set(
    unformattedFiles(context).flatMap((file) =>
      roots.map((root) => normalizeReportPath(file, root)),
    ),
  );
  return files.filter(({ path: name }) => reported.has(name));
}

export function formattedFiles(
  {
    files,
    settings,
    projectRoot,
    before,
    context,
  }: {
    files: readonly FixFile[];
    settings: RunSettings;
    projectRoot: string;
    before: ReadonlyMap<string, Buffer>;
    context: ToolContext;
  },
  written: string[],
): readonly FixFile[] {
  const { selectedRules } = settings;
  if (selectedRules.length === 0) {
    return files;
  }
  if (!selectedRules.includes(formatterOf(context.project.formatter).rule)) {
    return files.filter(
      ({ path: name }) =>
        written.includes(name) || changedFiles(projectRoot, [{ path: name }], before).length > 0,
    );
  }
  return settings.allFiles ? reportedFiles(context, files) : files;
}
