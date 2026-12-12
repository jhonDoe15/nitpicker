import { runEngineSync } from '../engine/engine-run.mts';
import { fieldOf, listOf, textOf, textsOf } from '../values/readers.mts';

export type RuleHeader = {
  readonly file: string;
  readonly id: string;
  readonly language: string;
  readonly severity: string;
  readonly labels: readonly string[];
  /** Whether the rule asks for types, so that it runs only with the TypeScript 7 compiler. */
  readonly types: boolean;
};

export function ruleHeaderOf(entry: unknown): RuleHeader {
  return {
    file: textOf(fieldOf(entry, 'file')),
    id: textOf(fieldOf(entry, 'id')),
    language: textOf(fieldOf(entry, 'language')),
    severity: textOf(fieldOf(entry, 'severity')),
    labels: textsOf(fieldOf(entry, 'labels')),
    types: fieldOf(entry, 'types') === true,
  };
}

/** The rules the files hold, as the engine's `check-rules` reads them; a file with a problem throws. */
export function ruleHeaders({
  binary,
  root,
  sources,
}: {
  readonly binary: string;
  readonly root: string;
  readonly sources: readonly string[];
}): RuleHeader[] {
  const run = runEngineSync(['check-rules', '--json', ...sources], { binary, cwd: root });
  if (run.status !== 0) {
    const problems = `${run.stdout}${run.stderr}`.trim();
    throw new Error(`the custom rule files have problems:\n${problems}`);
  }
  const lines = run.stdout.trim().split('\n');
  return listOf(JSON.parse(textOf(lines.at(-1)))).map(ruleHeaderOf);
}
