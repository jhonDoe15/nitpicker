import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { JAVA_FORMATTER_TOOLS } from '../../style/java-style.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import { textOf } from '../../../../../shared/values/readers.mts';

type FormatRun = {
  readonly modules: readonly { readonly reportRoot: string }[];
  readonly options: Readonly<Record<string, unknown>>;
};

export const FORMAT_FILES = 'format-files.txt';
export const REFUTED_FORMATTER_RULE = 'unconfirmed-formatter';
const FORMAT_RULES = new Set(['format', 'processing-error']);

function isFormat(finding: JavaFinding, tool: string): boolean {
  return finding.tool === tool && FORMAT_RULES.has(finding.rule);
}

function checkedFiles(modules: FormatRun['modules']): number {
  return modules.reduce((total, { reportRoot }) => {
    const file = path.join(reportRoot, FORMAT_FILES);
    const count = existsSync(file) ? Number(readFileSync(file, 'utf8').trim()) : 0;
    return total + (Number.isSafeInteger(count) && count > 0 ? count : 0);
  }, 0);
}

type Refuted = {
  readonly tool: string;
  readonly label: string;
  readonly failing: number;
  readonly checked: number;
};

function refutedFinding({ tool, label, failing, checked }: Refuted): JavaFinding {
  return {
    tool,
    rule: REFUTED_FORMATTER_RULE,
    path: '.',
    identity: REFUTED_FORMATTER_RULE,
    classification: 'descriptive',
    message: `${label} was chosen from the files' layout, not from the build, but ${String(failing)} of ${String(checked)} checked Java files are not formatted with it, so the project does not follow it and its format and processing-error findings are dropped. Pin "conventions.java.formatter" to check it anyway, or to "none" to stop this note.`,
  };
}

/**
 * The findings of every module, without the format findings of a Java formatter that only the files' vote
 * chose when its own check finds most checked files unformatted: the check refutes the vote. One descriptive
 * finding says so instead. A module of a Maven reactor leaves this to the reactor, which sums all modules.
 */
export function withoutRefutedFormat(
  finishes: readonly (() => readonly JavaFinding[])[],
  { modules, options }: FormatRun,
): JavaFinding[] {
  const findings = finishes.flatMap((finish) => finish());
  if (options['javaStyleVoted'] !== true || options['reactorFormat'] === true) {
    return findings;
  }
  const { tool, label } =
    JAVA_FORMATTER_TOOLS[textOf(options['javaStyle'])] ?? JAVA_FORMATTER_TOOLS.google;
  const failing = new Set(
    findings
      .filter((finding) => isFormat(finding, tool) && finding.rule === 'format')
      .map((finding) => finding.path),
  ).size;
  const checked = checkedFiles(modules);
  if (checked === 0 || failing * 2 <= checked) {
    return findings;
  }
  return [
    ...findings.filter((finding) => !isFormat(finding, tool)),
    refutedFinding({ tool, label, failing, checked }),
  ];
}
