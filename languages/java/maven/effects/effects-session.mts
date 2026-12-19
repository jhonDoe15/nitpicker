import type { EffectsJoin } from '../../builds/effects/effects-engine.mts';
import { stopToolCalls } from '../parallel/calls/tool-calls.mts';
import { startMavenEffects } from './maven-effects-engine.mts';

type Stoppable = { readonly stop: () => void } | undefined;

function skipEffects(): undefined {
  return undefined;
}

export function withMavenEffects<Result>(
  engine: Parameters<typeof startMavenEffects>[0],
  analyze: () => Result,
  hosts: Stoppable,
): Result {
  let joinEffects: EffectsJoin = skipEffects;
  try {
    joinEffects = startMavenEffects(engine);
    return analyze();
  } finally {
    joinEffects();
    stopToolCalls();
    hosts?.stop();
  }
}
