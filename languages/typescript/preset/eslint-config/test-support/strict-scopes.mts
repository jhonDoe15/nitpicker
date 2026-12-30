import type { Linter } from 'eslint';
import { fieldOf, listOf, textOf } from '../../../../../shared/values/readers.mts';
import { type PolicyProject, policyPart } from '../../test-support/policy-part.mts';

const STRICT_PARTS = [
  'production-policy',
  'syntax',
  'typed',
  'data-and-state',
  'atomic-updates',
  'tests',
];

/** The entries that every project gets, whatever it depends on. */
export async function strictPresetConfig(project: PolicyProject = {}): Promise<Linter.Config[]> {
  return policyPart(STRICT_PARTS, project);
}

/** The bans on the syntax of production code. */
export async function strictSyntaxPolicy(): Promise<Linter.Config[]> {
  return policyPart(['syntax']);
}

async function strictPolicyIn(folder: string): Promise<Linter.Config[]> {
  return (await strictSyntaxPolicy()).filter(
    ({ files }) => files === undefined || JSON.stringify(files).includes(`/${folder}/`),
  );
}

/** Those bans in domain code. */
export async function strictDomainPolicy(): Promise<Linter.Config[]> {
  return strictPolicyIn('domain');
}

/** Those bans in adapters. */
export async function strictAdaptersPolicy(): Promise<Linter.Config[]> {
  return strictPolicyIn('adapters');
}

/** The rules for tests. */
export async function strictTestsPolicy(): Promise<Linter.Config[]> {
  return policyPart(['tests']);
}

/** The options of a rule, for each entry that gives it some. */
export function ruleOptions(config: readonly Linter.Config[], rule: string): unknown[][] {
  return config.flatMap(({ rules }) => {
    const setting = listOf(rules?.[rule]);
    return setting.length > 1 ? [setting.slice(1)] : [];
  });
}

/** The selectors that `no-restricted-syntax` bans: in production code, config files, domain code and adapters. */
export function restrictedSyntaxOf(config: readonly Linter.Config[]): unknown[][] {
  return ruleOptions(config, 'no-restricted-syntax');
}

/** The bans on syntax in production code whose message matches. */
export async function syntaxBans(message: RegExp): Promise<unknown[]> {
  const [source = []] = restrictedSyntaxOf(await strictSyntaxPolicy());
  return source.filter((ban) => message.test(textOf(fieldOf(ban, 'message'))));
}
