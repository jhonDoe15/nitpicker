import { compactGraphText } from '../cruiser/compact-graph.mts';
import {
  type CliSettings,
  type Options,
  fields,
  present,
  property,
} from '../cruiser/cli-steps.mts';
import { type Cruiser, call } from '../cruiser/cruiser-source.mts';
import { freshResolving } from '../cruiser/fresh-resolving.mts';
import { checkedCruise, engineGraphText } from '../engine-graph/engine-cruise.mts';

type CruiseInputs = {
  readonly patterns: readonly string[];
  readonly settings: CliSettings;
  readonly checks?: string | undefined;
};

async function validOptions({ patterns, settings }: CruiseInputs, cruiser: Cruiser) {
  const [valid, normalize, validRuleSet] = await Promise.all([
    cruiser.exported('main/options/assert-validity.mjs', 'assertCruiseOptionsValid'),
    cruiser.exported('main/options/normalize.mjs', 'normalizeCruiseOptions'),
    cruiser.exported('main/rule-set/assert-validity.mjs'),
  ]);
  const options: Options = fields(call(normalize, [call(valid, [settings.options]), patterns]));
  if (present(options['ruleSet'])) {
    call(validRuleSet, [options['ruleSet']]);
  }
  return options;
}

/** The graph as dependency-cruiser's own cruise makes it. */
export async function cruiserCruise(inputs: CruiseInputs, cruiser: Cruiser): Promise<string> {
  const { patterns, settings } = inputs;
  await freshResolving(settings, await validOptions(inputs, cruiser), cruiser);
  const cruise = await cruiser.exported('main/cruise.mjs');
  const { options, resolveOptions, transpileOptions } = settings;
  const reported = await call(cruise, [patterns, options, resolveOptions, transpileOptions]);
  return compactGraphText(String(property(reported, 'output')));
}

/**
 * The graph as the engine makes it, or as dependency-cruiser does for a config the engine does not follow. Either way
 * the engine does the checks.
 */
export async function cruiseGraph(inputs: CruiseInputs, cruiser: Cruiser): Promise<string> {
  const { checks, ...cruise } = inputs;
  const options = await validOptions(inputs, cruiser);
  const told = await engineGraphText({ ...cruise, options, checks }, cruiser);
  if (told !== undefined) {
    return told;
  }
  const text = await cruiserCruise(inputs, cruiser);
  return checks === undefined ? text : checkedCruise(text, checks);
}
