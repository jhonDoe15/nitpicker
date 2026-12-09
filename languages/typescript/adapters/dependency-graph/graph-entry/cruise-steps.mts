import { isPlainObject, listOf } from '../../../../../shared/values/readers.mts';
import { compactGraphText, withoutDependencyCycle } from '../shared-graph/compact-graph.mts';
import { type CliSettings, type Options, present, property } from './cli-steps.mts';
import { type Cruiser, call } from './cruiser-source.mts';

type CruiseInputs = {
  readonly patterns: readonly string[];
  readonly settings: CliSettings;
  readonly ownSteps: boolean;
};

function fields(value: unknown): Options {
  return isPlainObject(value) ? value : {};
}

async function cruiserCruise({ patterns, settings }: CruiseInputs, cruiser: Cruiser) {
  const cruise = await cruiser.exported('main/cruise.mjs');
  const { options, resolveOptions, transpileOptions } = settings;
  const reported = await call(cruise, [patterns, options, resolveOptions, transpileOptions]);
  return compactGraphText(String(property(reported, 'output')));
}

async function collapsed(modules: unknown, pattern: unknown, cruiser: Cruiser): Promise<unknown> {
  const consolidate = await cruiser.exported('graph-utl/consolidate-to-pattern.mjs');
  const compare = await cruiser.exported('graph-utl/compare.mjs', 'compareModules');
  const strip = await cruiser.exported('graph-utl/strip-self-transitions.mjs');
  return [...listOf(call(consolidate, [modules, pattern]))]
    .sort((left, right) => Number(call(compare, [left, right])))
    .map((module) => call(strip, [module]));
}

async function resummarized(result: Options, options: Options, cruiser: Cruiser) {
  const applyFilters = await cruiser.exported('graph-utl/filter-bank.mjs', 'applyFilters');
  const summarize = await cruiser.exported('analyze/summarize/index.mjs');
  const filtered = call(applyFilters, [result['modules'], options]);
  const modules = Object.hasOwn(options, 'collapse')
    ? await collapsed(filtered, options['collapse'], cruiser)
    : filtered;
  const summary = fields(result['summary']);
  const optionsUsed = fields(summary['optionsUsed']);
  const args = optionsUsed['args'];
  const argumentText = present(args) ? String(args) : '';
  return {
    ...result,
    summary: {
      ...summary,
      ...fields(
        call(summarize, [
          modules,
          { ...optionsUsed, ...options },
          argumentText.split(' '),
          result['folders'],
        ]),
      ),
      environment: summary['environment'],
    },
    modules,
  };
}

async function analysisSteps(cruiser: Cruiser) {
  const [options, ruleSet, validRuleSet, files, resolve, extract, analyze] = await Promise.all([
    cruiser.module('main/options/normalize.mjs'),
    cruiser.exported('main/rule-set/normalize.mjs'),
    cruiser.exported('main/rule-set/assert-validity.mjs'),
    cruiser.exported('main/files-and-dirs/normalize.mjs'),
    cruiser.exported('main/resolve-options/normalize.mjs'),
    cruiser.exported('extract/index.mjs'),
    cruiser.exported('analyze/index.mjs'),
  ]);
  const normalizeOptions = property(options, 'normalizeCruiseOptions');
  return { normalizeOptions, ruleSet, validRuleSet, files, resolve, extract, analyze };
}

async function cruisedText(inputs: CruiseInputs, options: Options, cruiser: Cruiser) {
  const steps = await analysisSteps(cruiser);
  const { patterns, settings } = inputs;
  if (present(options['ruleSet'])) {
    options['ruleSet'] = call(steps.ruleSet, [call(steps.validRuleSet, [options['ruleSet']])]);
  }
  const files = call(steps.files, [patterns]);
  const tsConfig = property(settings.transpileOptions, 'tsConfig');
  const resolveOptions = await call(steps.resolve, [settings.resolveOptions, options, tsConfig]);
  const extracted = call(steps.extract, [
    files,
    options,
    resolveOptions,
    settings.transpileOptions,
  ]);
  const result = fields(call(steps.analyze, [extracted, options, files]));
  const report = await resummarized(result, options, cruiser);
  call(await cruiser.exported('utl/regex-util.mjs', 'clearRegExpCache'), []);
  return JSON.stringify(report, withoutDependencyCycle);
}

export async function cruiseGraph(inputs: CruiseInputs, cruiser: Cruiser): Promise<string> {
  const valid = await cruiser.exported(
    'main/options/assert-validity.mjs',
    'assertCruiseOptionsValid',
  );
  const normalize = await cruiser.exported('main/options/normalize.mjs', 'normalizeCruiseOptions');
  const options = fields(
    call(normalize, [call(valid, [inputs.settings.options]), inputs.patterns]),
  );
  return present(options['cache']) || !inputs.ownSteps
    ? cruiserCruise(inputs, cruiser)
    : cruisedText(inputs, options, cruiser);
}
