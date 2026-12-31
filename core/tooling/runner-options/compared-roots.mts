import { realpathSync } from 'node:fs';

type ComparedRoots = {
  readonly policyRoot: string | undefined;
  readonly baselineRoot: string | undefined;
  readonly liveRoot: string | undefined;
};

export function comparedRoots(values: ReadonlyMap<string, string>): ComparedRoots {
  return {
    policyRoot: realpathOptional(values.get('--policy-root')),
    baselineRoot: realpathOptional(values.get('--baseline-root')),
    liveRoot: realpathOptional(values.get('--live-root')),
  };
}

function realpathOptional(directory: string | undefined): string | undefined {
  return directory === undefined ? undefined : realpathSync(directory);
}
