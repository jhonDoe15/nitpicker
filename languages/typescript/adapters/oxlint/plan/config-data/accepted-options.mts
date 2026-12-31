import { ESLint, type Linter } from 'eslint';
import { fieldOf, fieldsOf, listOf } from '../../../../../../shared/values/readers.mts';

export type RuleOptions = {
  readonly ruleId: string;
  readonly options: readonly unknown[];
  readonly plugins: NonNullable<Linter.Config['plugins']>;
};

/** What a rule makes of the options a config gives it: the ones it runs with, or why it does not take them. */
export type Accepted =
  | { readonly written: readonly unknown[]; readonly runs: readonly unknown[] }
  | { readonly written: readonly unknown[]; readonly refused: string };

const ANY_FILE = 'any.js';
const ERROR = 2;

export async function configMadeOf(entries: readonly Linter.Config[]): Promise<unknown> {
  const eslint = new ESLint({ overrideConfigFile: true, overrideConfig: [...entries] });
  const config: unknown = await eslint.calculateConfigForFile(ANY_FILE);
  return config;
}

export function reasonOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

async function acceptedTogether(round: readonly RuleOptions[]): Promise<Accepted[]> {
  const plugins = Object.fromEntries(round.flatMap((asked) => Object.entries(asked.plugins)));
  const rules = Object.fromEntries(
    round.map(({ ruleId, options }): [string, Linter.RuleEntry] => [ruleId, [ERROR, ...options]]),
  );
  const taken = fieldsOf(fieldOf(await configMadeOf([{ plugins, rules }]), 'rules'));
  return round.map(({ ruleId, options }) => ({
    written: options,
    runs: listOf(taken[ruleId]).slice(1),
  }));
}

async function acceptedAlone(asked: RuleOptions): Promise<Accepted[]> {
  try {
    return await acceptedTogether([asked]);
  } catch (error) {
    return [{ written: asked.options, refused: reasonOf(error) }];
  }
}

/**
 * Asks ESLint about all rules of a round at once. It names only the first mistake of a config, so a round with one
 * is asked rule by rule. The rules of a round differ, and so do its plugins in name or not at all.
 */
export async function acceptedOptions(round: readonly RuleOptions[]): Promise<Accepted[]> {
  try {
    return await acceptedTogether(round);
  } catch {
    return (await Promise.all(round.map(acceptedAlone))).flat();
  }
}
