import { readFileSync } from 'node:fs';
import path from 'node:path';
import { whenInvoked } from '../../shared/entry/when-invoked.mjs';
import { type Fields, listOf, requiredFields, requiredText } from '../json/fields.mts';

const RECORDED_RESULT_TOOLS = new Set(['coverage', 'crap']);
const UNRUN_RULES = new Set(['rule-crashed', 'rule-not-run']);
const UNRUN_NOTE = /^\S+ \(head\): .* did not run: /u;

export type CleanAreas = {
  readonly pendingRules: readonly string[];
  readonly notYetClean: readonly string[];
  readonly coverageNotYetClean: readonly string[];
};

export type Finding = {
  readonly tool: string;
  readonly rule: string;
  readonly path: string;
};

export function isUnder(file: string, area: string): boolean {
  if (area.endsWith('*')) {
    const folder = area.slice(0, -1);
    return `${path.posix.dirname(file)}/` === (folder === '' ? './' : folder);
  }
  return area.endsWith('/') ? file.startsWith(area) : file === area;
}

function isHeld({ tool, rule, path: file }: Finding, areas: CleanAreas): boolean {
  if (RECORDED_RESULT_TOOLS.has(tool)) {
    return !areas.coverageNotYetClean.some((area) => isUnder(file, area));
  }
  return !(
    areas.pendingRules.includes(rule) || areas.notYetClean.some((area) => isUnder(file, area))
  );
}

export function uncleanFindings(findings: readonly Finding[], areas: CleanAreas): Finding[] {
  return findings.filter((finding) => isHeld(finding, areas));
}

function entries(value: unknown): Fields[] {
  return listOf(value).map((entry) => requiredFields(entry, 'a report entry'));
}

export function unrunNotes(report: string): string[] {
  const lines = report.split('\n');
  const heading = lines.lastIndexOf('Notes:');
  return heading === -1 ? [] : lines.slice(heading + 1).filter((line) => UNRUN_NOTE.test(line));
}

export type KeptRun = {
  readonly findings: unknown;
  readonly toolErrors: unknown;
  readonly report: string;
};

function findingOf(entry: Fields): Finding {
  return {
    tool: requiredText(entry['tool'], 'tool'),
    rule: requiredText(entry['rule'], 'rule'),
    path: requiredText(entry['path'], 'path'),
  };
}

export function keepCleanProblems(run: KeptRun, areas: CleanAreas): string[] {
  const failed = entries(run.toolErrors).map(
    (error) => `${String(error['tool'])} did not finish: ${String(error['message'])}`,
  );
  const found = entries(run.findings);
  const unrunRules = found
    .filter((finding) => UNRUN_RULES.has(String(finding['rule'])))
    .map((finding) => String(finding['message']));
  const enforceable = found
    .filter((finding) => finding['classification'] === 'enforceable')
    .map(findingOf);
  return [
    ...failed,
    ...unrunNotes(run.report),
    ...unrunRules,
    ...uncleanFindings(enforceable, areas).map(
      ({ tool, rule, path: file }) => `${file}: ${tool}/${rule}`,
    ),
  ];
}

function readJson(file: string): unknown {
  return JSON.parse(readFileSync(file, 'utf8'));
}

export function readAreas(value: unknown): CleanAreas {
  const fields = requiredFields(value, 'clean-areas.json');
  function list(key: keyof CleanAreas): string[] {
    return listOf(fields[key]).map((entry) => requiredText(entry, key));
  }
  return {
    pendingRules: list('pendingRules'),
    notYetClean: list('notYetClean'),
    coverageNotYetClean: list('coverageNotYetClean'),
  };
}

export function keepCleanCommand(
  args: readonly string[],
  { stderr }: { readonly stderr: { write(text: string): unknown } },
): number {
  const [reports, areasFile = path.join(import.meta.dirname, 'clean-areas.json')] = args;
  if (reports === undefined) {
    throw new Error('Name the report folder of the --all run.');
  }
  const run = {
    findings: readJson(path.join(reports, 'findings.json')),
    toolErrors: readJson(path.join(reports, 'tool-errors.json')),
    report: readFileSync(path.join(reports, 'report.txt'), 'utf8'),
  };
  const problems = keepCleanProblems(run, readAreas(readJson(areasFile)));
  if (problems.length === 0) {
    return 0;
  }
  stderr.write(`Areas that were clean have findings again:\n${problems.join('\n')}\n`);
  return 1;
}

whenInvoked(import.meta.url, (args) => {
  process.exitCode = keepCleanCommand(args, { stderr: process.stderr });
});
