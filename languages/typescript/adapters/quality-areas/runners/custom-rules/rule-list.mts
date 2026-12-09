import { LABELS } from '../../../../../../core/labels/taxonomy.mts';
import { runEngineSync } from '../../../../../../shared/engine/engine-run.mts';
import { fieldOf, listOf, textOf, textsOf } from '../../../../../../shared/values/readers.mts';

export type RuleHeader = {
  readonly file: string;
  readonly id: string;
  readonly language: string;
  readonly severity: string;
  readonly labels: readonly string[];
};

const PRESET_NAMES: Readonly<Record<string, string>> = {
  typescript: 'TypeScript',
  javascript: 'JavaScript',
  java: 'Java',
};

function headerOf(entry: unknown): RuleHeader {
  return {
    file: textOf(fieldOf(entry, 'file')),
    id: textOf(fieldOf(entry, 'id')),
    language: textOf(fieldOf(entry, 'language')),
    severity: textOf(fieldOf(entry, 'severity')),
    labels: textsOf(fieldOf(entry, 'labels')),
  };
}

/** What is wrong with a rule for a project whose preset runs rules of `languages`, if anything. */
export function problemOf(rule: RuleHeader, languages: readonly string[]): string | undefined {
  if (!languages.includes(rule.language)) {
    const names = languages.map((language) => PRESET_NAMES[language] ?? language).join(' and ');
    return (
      `${rule.file}: rule ${rule.id} is a ${rule.language} rule, ` +
      `and this project runs ${names} rules only`
    );
  }
  const unknown = rule.labels.find((label) => !LABELS.includes(label));
  return unknown === undefined
    ? undefined
    : `${rule.file}: label "${unknown}" of rule ${rule.id} is none of ${LABELS.join(', ')}`;
}

/** Runs each rule's `examples`; a rule that no longer matches its own example stops the analyzer like a bad file. */
function checkExamples(binary: string, root: string, sources: readonly string[]): void {
  const run = runEngineSync(['test-rules', ...sources], { binary, cwd: root });
  if (run.status !== 0) {
    const problems = run.status === 1 ? run.stdout.trim() : `${run.stdout}${run.stderr}`.trim();
    throw new Error(`the custom rule examples do not hold:\n${problems}`);
  }
}

/**
 * The rules the files hold, read and checked by the engine, with their examples run; a rule file with a problem
 * stops the analyzer.
 */
export function listRules(
  binary: string,
  root: string,
  sources: readonly string[],
  { languages }: { readonly languages: readonly string[] },
): RuleHeader[] {
  const run = runEngineSync(['check-rules', '--json', ...sources], { binary, cwd: root });
  if (run.status !== 0) {
    const problems = `${run.stdout}${run.stderr}`.trim();
    throw new Error(`the custom rule files have problems:\n${problems}`);
  }
  const lines = run.stdout.trim().split('\n');
  const rules = listOf(JSON.parse(lines.at(-1) ?? '[]')).map(headerOf);
  const problems = rules
    .map((rule) => problemOf(rule, languages))
    .filter((problem) => problem !== undefined);
  if (problems.length > 0) {
    throw new Error(`the custom rule files have problems:\n${problems.join('\n')}`);
  }
  checkExamples(binary, root, sources);
  return rules;
}
