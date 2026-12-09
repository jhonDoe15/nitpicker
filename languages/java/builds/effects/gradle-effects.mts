import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { type EngineEnvironment, type EngineHooks } from '../../../../shared/engine/engine-run.mts';
import { TOOL_RUN_CEILING_MS } from '../../../../shared/processes/deadlines.mts';
import {
  fieldOf,
  messageOf,
  parseJson,
  textOf,
  textsOf,
} from '../../../../shared/values/readers.mts';
import { type AsmPassRun, runAsmPass } from './asm-pass.mts';
import { type EffectsModuleRun, effectsOnEngine } from './effects-engine.mts';

export const EFFECTS_ENGINE_REQUEST = 'effects-engine.json';

type Deferred = EffectsModuleRun & {
  readonly request: string;
  readonly input: string;
  readonly javaHome: string;
  readonly pass: Omit<AsmPassRun, 'lines' | 'output' | 'environment'>;
};
type AsmPass = (run: AsmPassRun) => void;
type Finish = {
  readonly environment: EngineEnvironment;
  readonly log?: EngineHooks['log'];
  readonly run?: EngineHooks['run'];
  readonly asmPass?: AsmPass;
};

function deferredIn(reportRoot: string): Deferred | undefined {
  const request = path.join(reportRoot, EFFECTS_ENGINE_REQUEST);
  if (!existsSync(request)) {
    return undefined;
  }
  const parsed = parseJson(readFileSync(request, 'utf8'));
  const input = textOf(fieldOf(parsed, 'input'));
  return {
    id: reportRoot,
    request,
    input,
    lines: readFileSync(input, 'utf8')
      .split(/\r\n|\r|\n/u)
      .filter((line) => line !== ''),
    output: textOf(fieldOf(parsed, 'output')),
    javaHome: textOf(fieldOf(parsed, 'javaHome')),
    pass: {
      java: textOf(fieldOf(parsed, 'java')),
      libraries: textsOf(fieldOf(parsed, 'libraries')),
      asm: textOf(fieldOf(parsed, 'asm')),
      cwd: textOf(fieldOf(parsed, 'cwd')),
      timeoutMs: TOOL_RUN_CEILING_MS,
    },
  };
}

function unavailable(output: string, error: unknown): void {
  rmSync(output, { force: true });
  writeFileSync(
    output,
    `${JSON.stringify({ unavailable: `${messageOf(error)}; its rules did not run` })}\n`,
  );
}

function readable(reportRoot: string): Deferred | undefined {
  try {
    return deferredIn(reportRoot);
  } catch (error) {
    rmSync(path.join(reportRoot, EFFECTS_ENGINE_REQUEST), { force: true });
    unavailable(path.join(reportRoot, 'effects.json'), error);
    return undefined;
  }
}

type JdkGroup = { readonly javaHome: string; readonly modules: readonly Deferred[] };

function byJdk(modules: readonly Deferred[]): JdkGroup[] {
  const groups = new Map<string, Deferred[]>();
  for (const module of modules) {
    const group = groups.get(module.javaHome);
    if (group) {
      group.push(module);
    } else {
      groups.set(module.javaHome, [module]);
    }
  }
  return [...groups].map(([javaHome, grouped]) => ({ javaHome, modules: grouped }));
}

function passed(module: Deferred, { environment, asmPass = runAsmPass }: Finish): void {
  try {
    asmPass({ ...module.pass, lines: module.lines, output: module.output, environment });
  } catch (error) {
    unavailable(module.output, error);
  }
}

function finishGroup({ javaHome, modules }: JdkGroup, finish: Finish): void {
  const engine = effectsOnEngine(
    modules,
    { javaHome, environment: finish.environment },
    { run: finish.run, log: finish.log },
  );
  if (engine) {
    return;
  }
  for (const module of modules) {
    passed(module, finish);
  }
}

/**
 * Runs the effects rules that the Gradle tasks left to one engine process for the whole build:
 * each task wrote its input lines and `effects-engine.json` in its report folder in place of
 * `effects.json`. Modules on the same JDK share one engine run; when the engine fails, the ASM pass
 * runs for each module as the Gradle task would have.
 */
export function finishGradleEffects(reportRoots: readonly string[], finish: Finish): void {
  const deferred = reportRoots.map(readable).filter((module) => module !== undefined);
  for (const group of byJdk(deferred)) {
    finishGroup(group, finish);
  }
  for (const module of deferred) {
    rmSync(module.request, { force: true });
    rmSync(module.input, { force: true });
  }
}
