import { LABELS } from '../../../../../../core/labels/taxonomy.mts';
import { runEngineSync } from '../../../../../../shared/engine/engine-run.mts';
import {
  ruleHeaders,
  type RuleHeader,
} from '../../../../../../shared/custom-rules/rule-headers.mts';

const PRESET_NAMES: Readonly<Record<string, string>> = {
  typescript: 'TypeScript',
  javascript: 'JavaScript',
  java: 'Java',
};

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

function checkExamples(
  binary: string,
  root: string,
  { sources, compiler }: { readonly sources: readonly string[]; readonly compiler?: string },
): void {
  const types = compiler === undefined ? [] : ['--compiler', compiler];
  const run = runEngineSync(['test-rules', ...types, ...sources], { binary, cwd: root });
  if (run.status !== 0) {
    const problems = run.status === 1 ? run.stdout.trim() : `${run.stdout}${run.stderr}`.trim();
    throw new Error(`the custom rule examples do not hold:\n${problems}`);
  }
}

/**
 * The rules the files hold, read and checked by the engine, with their examples run; a rule file with a problem
 * stops the analyzer.
 */
export function listRules({
  binary,
  root,
  sources,
  languages,
  compiler,
}: {
  readonly binary: string;
  readonly root: string;
  readonly sources: readonly string[];
  readonly languages: readonly string[];
  /** The TypeScript 7 compiler, which the examples of rules that ask for types need. */
  readonly compiler?: string;
}): RuleHeader[] {
  const rules = ruleHeaders({ binary, root, sources });
  const problems = rules
    .map((rule) => problemOf(rule, languages))
    .filter((problem) => problem !== undefined);
  if (problems.length > 0) {
    throw new Error(`the custom rule files have problems:\n${problems.join('\n')}`);
  }
  const typed = compiler !== undefined && rules.some((rule) => rule.types);
  checkExamples(binary, root, typed ? { sources, compiler } : { sources });
  return rules;
}
