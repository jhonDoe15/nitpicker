import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { inspect } from 'node:util';
import { RUN_ALONE_STATUS } from '../../../../../../shared/processes/run-hosts/run-host-client.mts';
import { fieldOf, fieldsOf, textOf, textsOf } from '../../../../../../shared/values/readers.mts';
import { isInvokedModule } from '../../../typed/output/invoked-module.mts';
import reportToFile, { KNIP_REPORT_FILE_VARIABLE } from '../knip-reporter.mts';
import { guardKnipManifest } from '../manifest-guard.mts';
import { canWatchImports, watchedImports } from './scope/imported-modules.mts';
import { type HostedKnip, type Knip, hostedKnip, loadedKnip } from './scope/loaded-knip.mts';
import { withFreshModules } from './scope/module-cache.mts';
import {
  SPENT_HOST_STATUS,
  hasSameMarks,
  keptStackTraces,
  processMarks,
} from './scope/process-marks.mts';

type KnipRun = { readonly config: string; readonly report: string };

type Request = { readonly dist: string; readonly runs: readonly KnipRun[] };

const FAILED_STATUS = 1;

function requestOf([dist = '', ...files]: readonly string[]): Request {
  const runs = Array.from({ length: Math.floor(files.length / 2) }, (_, index) => ({
    config: textOf(files[index * 2]),
    report: textOf(files[index * 2 + 1]),
  }));
  return { dist, runs };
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

async function reported(knip: Knip, run: KnipRun): Promise<unknown> {
  process.env[KNIP_REPORT_FILE_VARIABLE] = run.report;
  const options = await knip.createOptions({ args: { config: run.config } });
  const results = fieldOf(await knip.run(options), 'results');
  await reportToFile(reporterInput(options, results));
  return results;
}

async function ownKnip(dist: string): Promise<Knip> {
  try {
    return await loadedKnip(dist);
  } catch (error) {
    throw new Error(`knip could not be loaded from ${dist}`, { cause: error });
  }
}

async function runAll({ dist, runs }: Request): Promise<void> {
  guardKnipManifest(path.join(process.cwd(), 'package.json'));
  try {
    const knip = await ownKnip(dist);
    for (const run of runs) {
      await reported(knip, run);
    }
  } catch (error) {
    process.stderr.write(`${inspect(error)}\n`);
  }
}

const loaded = new Map<string, Promise<HostedKnip>>();
const folderOwners = new Map<string, string>();

function hosted(dist: string): Promise<HostedKnip> {
  const known = loaded.get(dist) ?? hostedKnip(dist);
  loaded.set(dist, known);
  return known;
}

function ownsFolders(folders: readonly string[], owner: string): boolean {
  const owners = folders.map((folder) => {
    const known = folderOwners.get(folder) ?? owner;
    folderOwners.set(folder, known);
    return known;
  });
  return owners.every((known) => known === owner);
}

async function packageStatus(knip: HostedKnip, runs: readonly KnipRun[]): Promise<number> {
  const folder = process.cwd();
  await knip.startPackage(folder);
  for (const run of runs) {
    const results = await reported(knip, run);
    if (!ownsFolders(textsOf(fieldOf(results, 'includedWorkspaceDirs')), folder)) {
      return RUN_ALONE_STATUS;
    }
  }
  return 0;
}

async function leavingStatus(knip: HostedKnip, { dist, runs }: Request): Promise<number> {
  const imports = watchedImports({
    folder: process.cwd(),
    ownFolders: [
      path.dirname(dist),
      knip.kept.folder,
      ...knip.packageFolders,
      ...runs.map((run) => path.dirname(run.config)),
    ],
  });
  const restoreStackTraces = keptStackTraces();
  try {
    const before = processMarks();
    const { status, isKept } = await withFreshModules(knip.kept, async () => ({
      status: await packageStatus(knip, runs),
      isKept: imports.keptModules(),
    }));
    if (!isKept && hasSameMarks(before, processMarks())) {
      return status;
    }
    return status === 0 ? SPENT_HOST_STATUS : FAILED_STATUS;
  } finally {
    restoreStackTraces();
    imports.stop();
  }
}

export async function hostedRun(args: readonly string[]): Promise<number> {
  const request = requestOf(args);
  if (!(canWatchImports() && ownsFolders([process.cwd()], process.cwd()))) {
    return RUN_ALONE_STATUS;
  }
  const releaseManifest = guardKnipManifest(path.join(process.cwd(), 'package.json'));
  const hostArguments = process.argv;
  try {
    const knip = await hosted(request.dist);
    process.argv = [process.execPath, fileURLToPath(import.meta.url), ...args];
    return await leavingStatus(knip, request);
  } catch (error) {
    process.stderr.write(`${inspect(error)}\n`);
    return FAILED_STATUS;
  } finally {
    process.argv = hostArguments;
    releaseManifest();
  }
}

if (isInvokedModule(import.meta.url)) {
  await runAll(requestOf(process.argv.slice(2)));
  process.exitCode = 0;
}
