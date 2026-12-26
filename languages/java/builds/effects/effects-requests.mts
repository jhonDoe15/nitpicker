import { createHash } from 'node:crypto';
import {
  existsSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmdirSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { engineReadsJdk, findEngine } from '../../../../shared/engine/engine-binary.mts';
import { engineEnvironment } from '../../../../shared/engine/engine-environment.config.mts';
import type { EngineEnvironment } from '../../../../shared/engine/engine-run.mts';
import {
  serving,
  sessionFor,
  waitUntil,
} from '../../../../shared/engine/module/session/session-launch.mts';
import { TOOL_RUN_CEILING_MS } from '../../../../shared/processes/deadlines.mts';
import { parseJson } from '../../../../shared/values/readers.mts';
import { engineModule, type EffectsModuleRun } from './effects-engine.mts';

const ID_LENGTH = 16;
const REQUEST_SUFFIX = 'effects-module.json';
const ANSWER_SUFFIX = 'answer.json';
const FINISH_FILE = 'finish';

export type SessionModule = EffectsModuleRun & { readonly needs: readonly string[] };
type Jdk = { readonly javaHome: string; readonly environment: EngineEnvironment };

export function requestIdOf(module: string): string {
  const hash = createHash('sha256').update(module).digest('hex');
  return `effects-${hash.slice(0, ID_LENGTH)}`;
}

function sessionFile(folder: string, module: string, suffix: string): string {
  return path.join(folder, path.basename(`${requestIdOf(module)}.${suffix}`));
}

export function effectsSession(
  { javaHome, environment }: Jdk,
  variables: NodeJS.ProcessEnv = engineEnvironment(),
): string | undefined {
  const binary = findEngine(environment);
  return binary === undefined || !engineReadsJdk(javaHome)
    ? undefined
    : sessionFor(['--jdk', javaHome], { binary, environment }, { variables });
}

export function submitEffectsModule(folder: string, module: SessionModule): void {
  const id = requestIdOf(module.id);
  const request = sessionFile(folder, module.id, REQUEST_SUFFIX);
  rmSync(sessionFile(folder, module.id, ANSWER_SUFFIX), { force: true });
  rmSync(module.output, { force: true });
  writeFileSync(
    `${request}.part`,
    `${JSON.stringify({ ...engineModule(module), id, needs: module.needs.map(requestIdOf) })}\n`,
  );
  renameSync(`${request}.part`, request);
}

function written(output: string): boolean {
  if (statSync(output, { throwIfNoEntry: false })?.isFile() !== true) {
    return false;
  }
  try {
    parseJson(readFileSync(output, 'utf8'));
    return true;
  } catch {
    return false;
  }
}

function removeEnded(folder: string, gaveUp: boolean): void {
  if (existsSync(path.join(folder, FINISH_FILE)) && (gaveUp || !serving(folder))) {
    rmSync(folder, { recursive: true, force: true });
    const root = path.dirname(folder);
    if (existsSync(root) && readdirSync(root).length === 0) {
      rmdirSync(root);
    }
  }
}

export function awaitSessionEffects(
  folder: string,
  modules: readonly EffectsModuleRun[],
  ceilingMs: number = TOOL_RUN_CEILING_MS,
): boolean {
  const answers = modules.map(({ id }) => sessionFile(folder, id, ANSWER_SUFFIX));
  const ended = waitUntil(
    () => answers.every((answer) => existsSync(answer)) || !serving(folder),
    ceilingMs,
  );
  const complete = modules.every(({ output }) => written(output));
  removeEnded(folder, !ended);
  return complete;
}
