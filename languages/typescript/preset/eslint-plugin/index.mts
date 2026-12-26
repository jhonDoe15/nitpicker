import { readFileSync } from 'node:fs';
import type { ESLint, Rule } from 'eslint';
import { fieldsOf, parseJson } from '../../../../shared/values/readers.mts';
import { conditionsHold } from './engine/engine-requests.mts';
import { PLUGIN_RULE_PREFIX } from './engine/engine-rules.mts';
import { answeredByEngine } from './replay/engine-replay.mts';
import { RULE_AREAS } from './rule-data/rule-areas.mts';

type RuleTable = Readonly<Record<string, Rule.RuleModule>>;

export type NitpickerPlugin = ESLint.Plugin & {
  readonly meta: { readonly name: string; readonly version: string };
  readonly rules: RuleTable;
};

function ruleMetas(): [string, Rule.RuleMetaData][] {
  const entries = RULE_AREAS.flatMap((area) => {
    const file = new URL(`rule-data/${area}.json`, import.meta.url);
    return Object.entries(fieldsOf(parseJson(readFileSync(file, 'utf8'))));
  });
  return entries
    .map(([name, meta]): [string, Rule.RuleMetaData] => [name, fieldsOf(meta)])
    .toSorted(([left], [right]) => left.localeCompare(right));
}

function engineRule(name: string, meta: Rule.RuleMetaData): Rule.RuleModule {
  const ruleId = `${PLUGIN_RULE_PREFIX}${name}`;
  return answeredByEngine(ruleId, meta, (conditions, filename) =>
    conditionsHold(ruleId, conditions, filename),
  );
}

function rulesOnFirstUse(): () => RuleTable {
  let rules: RuleTable | undefined;
  return () => {
    rules ??= Object.fromEntries(ruleMetas().map(([name, meta]) => [name, engineRule(name, meta)]));
    return rules;
  };
}

const ruleTable = rulesOnFirstUse();

/** nitpicker's own rules: what `rule-data` says of each, and the engine's findings for it. */
export const nitpickerRules: NitpickerPlugin = {
  meta: { name: 'nitpicker', version: '0.1.0' },
  get rules() {
    return ruleTable();
  },
};
