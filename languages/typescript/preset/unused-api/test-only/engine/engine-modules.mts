import { mkdtempSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { runEngineSync } from '../../../../../../shared/engine/engine-run.mts';
import { runTemporaryFolder } from '../../../../../../shared/processes/run-folder/run-folder.mts';
import { removeQuietly } from '../../../../../../shared/values/cleanup/remove-quietly.mts';
import { readJson } from '../../../../../../shared/values/json/json-read.mts';
import { fieldOf, fieldsOf } from '../../../../../../shared/values/readers.mts';
import type { ImportFact, ModuleExports } from '../typed/graph-types.mts';

export type EngineModule = {
  readonly imports: readonly ImportFact[];
  readonly dynamicImports: readonly string[];
  readonly exports: ModuleExports;
  readonly members: Readonly<Record<string, readonly string[] | null>>;
  readonly sources: Readonly<Record<string, string>>;
};

export type ModulesRequest = {
  readonly files: readonly string[];
  readonly paths: Readonly<Record<string, string[]>>;
};

function isEngineModule(value: unknown): value is EngineModule {
  return Array.isArray(fieldOf(value, 'imports'));
}

export function engineModules(
  request: ModulesRequest,
  environment: NodeJS.ProcessEnv = process.env,
): ReadonlyMap<string, EngineModule> {
  const binary = request.files.length === 0 ? undefined : findEngine(environment);
  if (binary === undefined) {
    return new Map();
  }
  const work = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-modules-'));
  try {
    const asked = path.join(work, 'request.json');
    const out = path.join(work, 'modules.json');
    writeFileSync(asked, JSON.stringify(request));
    const argumentList = ['typescript-module-links', '--request', asked, '--out', out];
    const ended = runEngineSync(argumentList, { binary, environment });
    const value = ended.status === 0 ? readJson(out).value : undefined;
    return new Map(
      Object.entries(fieldsOf(fieldOf(value, 'modules'))).flatMap(([file, module]) =>
        isEngineModule(module) ? [[path.normalize(file), module] as const] : [],
      ),
    );
  } finally {
    removeQuietly(work);
  }
}

export function engineFacts(paths: ModulesRequest['paths']): {
  readonly answered: ReadonlyMap<string, EngineModule>;
  readonly read: (files: readonly string[]) => void;
} {
  const answered = new Map<string, EngineModule>();
  function read(files: readonly string[]): void {
    const unread = files.filter((file) => !answered.has(path.normalize(file)));
    for (const [file, facts] of engineModules({ files: unread, paths })) {
      answered.set(file, facts);
    }
  }
  return { answered, read };
}
