import type { JavaRunOptions } from '../../../adapters/typed/java-run-options.mts';
import { once } from '../../../../../shared/values/caching/memoized.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { launchReuseProcess, startReuseAhead, takeAhead } from '../reuse-ahead.mts';
import { survivesJson } from '../reuse-request.mts';
import { hasManySources } from '../reuse-start.mts';
import {
  AFTER_BUILD_PARTS,
  type AfterBuildInputs,
  type AfterBuildPart,
  type Surroundings,
} from './after-build-parts.mts';

export type AfterBuildRun = Surroundings & { readonly aside: boolean };

const IN_PROCESS: AfterBuildRun = { aside: false };

export function afterBuildRun(
  projectRoot: string,
  { environment, spawn }: JavaRunOptions,
  projects: readonly unknown[],
): AfterBuildRun {
  return {
    environment,
    spawn,
    aside: hasManySources(projectRoot, projects),
  };
}

export function startAfterBuild<Part extends AfterBuildPart>(
  part: Part,
  inputs: AfterBuildInputs[Part],
  { aside, ...surroundings }: AfterBuildRun = IN_PROCESS,
): () => unknown {
  function compute(): unknown {
    return AFTER_BUILD_PARTS[part](inputs, surroundings);
  }
  const request = { part, inputs };
  if (!aside || !survivesJson(request)) {
    return once(compute);
  }
  const written = JSON.stringify(request);
  startReuseAhead(written, (folder) => launchReuseProcess(folder, surroundings.environment));
  return once(() => {
    const done = takeAhead(written);
    return done === undefined ? compute() : fieldOf(done, 'value');
  });
}
