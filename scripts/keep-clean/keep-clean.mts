import { readFileSync } from 'node:fs';
import path from 'node:path';
import { whenInvoked } from '../../shared/entry/when-invoked.mjs';
import { type Fields, listOf, requiredFields, requiredText } from '../json/fields.mts';

const RECORDED_RESULT_TOOLS = new Set(['coverage', 'crap']);

export type CleanAreas = {
  readonly static: readonly string[];
  readonly coverage: readonly string[];
};

export type Finding = {
  readonly tool: string;
  readonly rule: string;
  readonly path: string;
};

export function isUnder(file: string, area: string): boolean {
  if (area === '*') {
    return !file.includes('/');
  }
  return area.endsWith('/') ? file.startsWith(area) : file === area;
}

export function uncleanFindings(findings: readonly Finding[], areas: CleanAreas): Finding[] {
  return findings.filter(({ tool, path: file }) => {
    const clean = RECORDED_RESULT_TOOLS.has(tool) ? areas.coverage : areas.static;
    return clean.some((area) => isUnder(file, area));
  });
}

function entries(value: unknown): Fields[] {
  return listOf(value).map((entry) => requiredFields(entry, 'a report entry'));
}

export function keepCleanProblems(
  findings: unknown,
  toolErrors: unknown,
  areas: CleanAreas,
): string[] {
  const failed = entries(toolErrors).map(
    (error) => `${String(error['tool'])} did not finish: ${String(error['message'])}`,
  );
  const enforceable = entries(findings)
    .filter((finding) => finding['classification'] === 'enforceable')
    .map((finding) => ({
      tool: requiredText(finding['tool'], 'tool'),
      rule: requiredText(finding['rule'], 'rule'),
      path: requiredText(finding['path'], 'path'),
    }));
  return [
    ...failed,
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
  const list = (key: 'static' | 'coverage'): string[] =>
    listOf(fields[key]).map((area) => requiredText(area, key));
  return { static: list('static'), coverage: list('coverage') };
}

export function keepCleanCommand(
  args: readonly string[],
  stderr: { write(text: string): unknown },
): number {
  const [reports, areasFile = path.join(import.meta.dirname, 'clean-areas.json')] = args;
  if (reports === undefined) {
    throw new Error('Name the report folder of the --all run.');
  }
  const problems = keepCleanProblems(
    readJson(path.join(reports, 'findings.json')),
    readJson(path.join(reports, 'tool-errors.json')),
    readAreas(readJson(areasFile)),
  );
  if (problems.length === 0) {
    return 0;
  }
  stderr.write(`Areas that were clean have findings again:\n${problems.join('\n')}\n`);
  return 1;
}

whenInvoked(import.meta.url, (args) => {
  process.exitCode = keepCleanCommand(args, process.stderr);
});
