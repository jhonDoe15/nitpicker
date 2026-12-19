import { existsSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { inspect } from 'node:util';
import { fieldOf, fieldsOf, textOf } from '../../../../../../shared/values/readers.mts';
import { KNIP_REPORT_FILE_VARIABLE } from '../knip-reporter.mts';

type KnipRun = { readonly config: string; readonly report: string };

type Request = { readonly dist: string; readonly reporter: string; readonly runs: KnipRun[] };

type Step = (input: unknown, more?: unknown) => Promise<unknown>;

type Knip = { readonly createOptions: Step; readonly run: Step; readonly runReporters: Step };

function requestOf([dist = '', reporter = '', ...files]: readonly string[]): Request {
  const runs = Array.from({ length: Math.floor(files.length / 2) }, (_, index) => ({
    config: textOf(files[index * 2]),
    report: textOf(files[index * 2 + 1]),
  }));
  return { dist, reporter, runs };
}

function isStep(value: unknown): value is Step {
  return typeof value === 'function';
}

async function stepOf(dist: string, file: string, name: string): Promise<Step> {
  const step: unknown = fieldOf(await import(pathToFileURL(path.join(dist, file)).href), name);
  if (!isStep(step)) {
    throw new TypeError(`knip has no ${name} in ${file}`);
  }
  return step;
}

async function loadedKnip(dist: string): Promise<Knip | undefined> {
  try {
    return await knipSteps(dist);
  } catch (error) {
    process.stderr.write(`knip could not be loaded from ${dist}: ${inspect(error)}\n`);
    return undefined;
  }
}

async function knipSteps(dist: string): Promise<Knip> {
  return {
    createOptions: await stepOf(dist, 'util/create-options.js', 'createOptions'),
    run: await stepOf(dist, 'run.js', 'run'),
    runReporters: await stepOf(dist, 'util/reporter.js', 'runReporters'),
  };
}

function reporterInput(options: unknown, results: unknown): Record<string, unknown> {
  const settings = fieldsOf(options);
  return {
    ...fieldsOf(results),
    report: settings['includedIssueTypes'],
    cwd: settings['cwd'],
    configFilePath: settings['configFilePath'],
    isDisableConfigHints: settings['isDisableConfigHints'],
    isDisableTagHints: settings['isDisableTagHints'],
    isProduction: settings['isProduction'],
    isShowProgress: settings['isShowProgress'],
    isTreatConfigHintsAsErrors: settings['isTreatConfigHintsAsErrors'],
    isTreatTagHintsAsErrors: settings['isTreatTagHintsAsErrors'],
    options: '',
    preprocessorOptions: '',
  };
}

async function reported(knip: Knip, reporter: string, run: KnipRun): Promise<void> {
  process.env[KNIP_REPORT_FILE_VARIABLE] = run.report;
  const options = await knip.createOptions({ args: { config: run.config, reporter: [reporter] } });
  const ran = await knip.run(options);
  await knip.runReporters([reporter], reporterInput(options, fieldOf(ran, 'results')));
}

async function ranKnip(knip: Knip, reporter: string, run: KnipRun): Promise<boolean> {
  try {
    await reported(knip, reporter, run);
    return existsSync(run.report);
  } catch (error) {
    process.stderr.write(`${inspect(error)}\n`);
    return false;
  }
}

async function runAll({ dist, reporter, runs }: Request): Promise<void> {
  const knip = await loadedKnip(dist);
  if (knip === undefined) {
    return;
  }
  for (const run of runs) {
    if (!(await ranKnip(knip, reporter, run))) {
      return;
    }
  }
}

await runAll(requestOf(process.argv.slice(2)));
process.exitCode = 0;
