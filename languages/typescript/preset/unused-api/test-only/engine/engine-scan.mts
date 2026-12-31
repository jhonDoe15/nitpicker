import { mkdtempSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { sharedOrOwnRun } from '../../../../../../shared/engine/checks-session/client.mts';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { TOOL_RUN_CEILING_MS } from '../../../../../../shared/processes/deadlines.mts';
import { runTemporaryFolder } from '../../../../../../shared/processes/run-folder/run-folder.mts';
import { removeQuietly } from '../../../../../../shared/values/cleanup/remove-quietly.mts';
import { readJson } from '../../../../../../shared/values/json/json-read.mts';
import { fieldOf, listOf, textOf } from '../../../../../../shared/values/readers.mts';
import { workspacePaths } from '../../workspace/entries.mts';
import type { Chain } from '../typed/graph-types.mts';
import { projectFiles } from './project-files.mts';
import type { ScanAsked, ScanUses } from './scan-types.mts';

type Lists = {
  readonly entries: readonly string[];
  readonly support: readonly string[];
  readonly public: readonly string[];
  readonly production: readonly string[];
};

type Written = { readonly steps: string; readonly ended: string; readonly out: string };

function written(asked: ScanAsked, scan: Lists, work: string): Written {
  const request = path.join(work, 'request.json');
  const out = path.join(work, 'scan.json');
  const steps = path.join(work, 'steps');
  const files = [...new Set([...scan.entries, ...scan.support, ...scan.production])];
  const paths = workspacePaths(asked.packagesInfo.packages, asked.layout);
  writeFileSync(request, JSON.stringify({ files, paths, scan }));
  const step = ['typescript-module-links', '--request', request, '--out', out];
  writeFileSync(steps, `${JSON.stringify(step)}\n`);
  return { steps, ended: path.join(work, 'ended'), out };
}

function scanned(asked: ScanAsked, scan: Lists): unknown {
  const { environment } = asked;
  const binary = findEngine(environment);
  if (binary === undefined) {
    return undefined;
  }
  const work = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-scan-'));
  try {
    const { steps, ended, out } = written(asked, scan, work);
    const call = ['project-checks', '--steps', steps, '--out', ended];
    const run = sharedOrOwnRun(call, { binary, environment, timeoutMs: TOOL_RUN_CEILING_MS });
    const answer = run.status === 0 ? readJson(out).value : undefined;
    if (fieldOf(answer, 'scan') === undefined) {
      process.emitWarning(`engine export scan not answered, Node reads instead: ${run.stderr}`);
    }
    return listOf(fieldOf(answer, 'unread')).length === 0 ? fieldOf(answer, 'scan') : undefined;
  } finally {
    removeQuietly(work);
  }
}

function chainOf(value: unknown): Chain {
  const hostName = fieldOf(value, 'hostName');
  return {
    hostFile: textOf(fieldOf(value, 'hostFile')),
    hostName: typeof hostName === 'string' ? hostName : undefined,
    node: {
      file: textOf(fieldOf(value, 'file')),
      name: textOf(fieldOf(value, 'name')),
      viaImport: fieldOf(value, 'viaImport') === true,
    },
  };
}

function declared(value: unknown): ReadonlySet<string> {
  return new Set(listOf(value).map((pair) => listOf(pair).map(textOf).join('\0')));
}

function usesFrom(found: unknown): ScanUses | undefined {
  const chains = listOf(fieldOf(found, 'chains')).map(chainOf);
  if (chains.length === 0) {
    return undefined;
  }
  const surface = declared(fieldOf(found, 'surface'));
  const production = declared(fieldOf(found, 'production'));
  return {
    chains,
    testUsed: declared(fieldOf(found, 'tested')),
    surface: () => surface,
    productionUsed: () => production,
  };
}

export function engineUses(asked: ScanAsked): ScanUses | 'ask-node' | undefined {
  const entries = asked.entryFiles;
  const first = scanned(asked, { entries, support: [], public: [], production: [] });
  if (first === undefined) {
    return 'ask-node';
  }
  if (fieldOf(first, 'reexported') !== true) {
    return undefined;
  }
  const { files, productionFiles, supportFiles } = projectFiles(asked);
  const found = scanned(asked, {
    entries,
    support: supportFiles,
    public: asked.publicFiles(files),
    production: productionFiles,
  });
  return found === undefined ? 'ask-node' : usesFrom(found);
}
