import { PACKAGE_ROOT } from '../../../../../../core/tooling/tool-resolution.mts';
import { readHeadPolicyFile } from '../../../../../../shared/head-policy.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import {
  compilerSetting,
  tsrsBuild,
  tsrsResolution,
} from '../../../typed-engine/compiler-binary.mts';

const TSGOLINT = 'tsgolint';
const TSRS = 'tsrs';
const PLAIN_TSGOLINT: TypedLinter = { name: TSGOLINT };

export type TypedLinter =
  | { readonly name: typeof TSGOLINT; readonly insteadOfTsrs?: string }
  | { readonly name: typeof TSRS; readonly file: string; readonly byDefault: boolean };

/**
 * The linter of the type-aware rules: the one inside tsrs, unless the config names tsgolint or the compiler tsgo.
 * Where that linter cannot start it is tsgolint, with the reason when the config asks for the other one.
 */
export function typedLinterOf(
  policy: unknown,
  environment: Environment,
  platform: string = process.platform,
): TypedLinter {
  const named = fieldOf(fieldOf(fieldOf(policy, 'tools'), 'eslint'), 'typedLinter');
  const byDefault = named === undefined && compilerSetting(policy) !== 'tsgo';
  if (named !== TSRS && !byDefault) {
    return PLAIN_TSGOLINT;
  }
  const linter = startableLinter(environment, platform);
  if (linter.name === TSRS) {
    return { ...linter, byDefault };
  }
  return byDefault ? PLAIN_TSGOLINT : linter;
}

/**
 * The linter of one type-aware pass. Without the engine's filter for the deprecated keys of other union members, only
 * a config that names the linter inside tsrs gets it.
 */
export function passLinterOf({
  environment,
  unfilteredKeys,
}: {
  readonly environment: Environment;
  readonly unfilteredKeys: boolean;
}): TypedLinter {
  const linter = typedLinterOf(readHeadPolicyFile(environment), environment);
  return linter.name === TSRS && linter.byDefault && unfilteredKeys ? PLAIN_TSGOLINT : linter;
}

function startableLinter(environment: Environment, platform: string) {
  if (platform === 'win32') {
    return {
      name: TSGOLINT,
      insteadOfTsrs: 'the linter inside tsrs cannot start on Windows',
    } as const;
  }
  const { file, failure } = tsrsResolution(PACKAGE_ROOT, environment);
  if (file !== undefined) {
    return { name: TSRS, file } as const;
  }
  const insteadOfTsrs =
    failure === undefined
      ? 'no tsrs build is installed'
      : `${failure.tool} cannot start (${failure.reason})`;
  return { name: TSGOLINT, insteadOfTsrs } as const;
}

/** The part of a cache key that tells the linter inside tsrs, and a stand-in for it, from tsgolint. */
export function typedLinterKey(policy: unknown, environment: Environment): string | undefined {
  const linter = typedLinterOf(policy, environment);
  if (linter.name === TSRS) {
    return `lint=${tsrsBuild(environment)}`;
  }
  return linter.insteadOfTsrs === undefined ? undefined : `lint=${TSGOLINT}`;
}
