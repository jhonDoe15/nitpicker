import { realpathSync } from 'node:fs';

export function comparedRoots(values: ReadonlyMap<string, string>) {
  return {
    policyRoot: realpathOptional(values.get('--policy-root')),
    baselineRoot: realpathOptional(values.get('--baseline-root')),
    liveRoot: realpathOptional(values.get('--live-root')),
  };
}

function realpathOptional(directory: string | undefined): string | undefined {
  return directory === undefined ? undefined : realpathSync(directory);
}
