import { PACKAGE_ROOT } from '../../../../../../core/tooling/tool-resolution.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { tsrsBuild, tsrsResolution } from '../../../typed-engine/compiler-binary.mts';

const TSGOLINT = 'tsgolint';
const TSRS = 'tsrs';

export type TypedLinter =
  | { readonly name: typeof TSGOLINT; readonly insteadOfTsrs?: string }
  | { readonly name: typeof TSRS; readonly file: string };

/** The linter of the type-aware rules, and why it is tsgolint when the config asks for the one inside tsrs. */
export function typedLinterOf(
  policy: unknown,
  environment: Environment,
  platform: string = process.platform,
): TypedLinter {
  if (fieldOf(fieldOf(fieldOf(policy, 'tools'), 'eslint'), 'typedLinter') !== TSRS) {
    return { name: TSGOLINT };
  }
  if (platform === 'win32') {
    return { name: TSGOLINT, insteadOfTsrs: 'the linter inside tsrs cannot start on Windows' };
  }
  const { file, failure } = tsrsResolution(PACKAGE_ROOT, environment);
  if (file !== undefined) {
    return { name: TSRS, file };
  }
  const insteadOfTsrs =
    failure === undefined
      ? 'no tsrs build is installed'
      : `${failure.tool} cannot start (${failure.reason})`;
  return { name: TSGOLINT, insteadOfTsrs };
}

/** The part of a cache key that tells results of the linter inside tsrs, and of its stand-in, from the default. */
export function typedLinterKey(policy: unknown, environment: Environment): string | undefined {
  const linter = typedLinterOf(policy, environment);
  if (linter.name === TSRS) {
    return `lint=${tsrsBuild(environment)}`;
  }
  return linter.insteadOfTsrs === undefined ? undefined : `lint=${TSGOLINT}`;
}
