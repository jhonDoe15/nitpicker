import path from 'node:path';
import { HEAD_POLICY_ENV } from '../../../../../shared/head-policy.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { readHeadPolicy, readLayout } from '../../head-policy.mts';
import { parsedTsconfig } from '../../modules/tsconfig-files.mts';
import { withRunnerTestPaths } from '../../test-runner/test-files/test-file-patterns.mts';
import { lintExceptions } from '../exceptions.mts';
import { policyValues } from './policy-values.mts';

const TSCONFIG = 'NITPICKER_DIFF_ESLINT_PROJECT_CONFIG';

/** Whether TypeScript writes decorator metadata with this tsconfig file. */
export function emitsMetadata(configFile: string): boolean {
  const { options } = parsedTsconfig(configFile);
  return options['experimentalDecorators'] === true && options['emitDecoratorMetadata'] === true;
}

/** What the engine asks about a project to say which files its coding standards are for. */
export function standardsRequest(environment: Environment): string {
  return JSON.stringify({
    policy: environment[HEAD_POLICY_ENV] || undefined,
    exceptions: lintExceptions(readHeadPolicy(environment).exceptions),
    codingStandards: true,
  });
}

/**
 * What the engine's lint policy asks about the project in `root`, as JSON. The engine wants every value by name, so
 * one that the project does not have is null in it.
 */
export async function policyRequest(root: string, environment: Environment): Promise<string> {
  const policy = readHeadPolicy(environment);
  const listed = readLayout(environment);
  const layout = withRunnerTestPaths(listed, root);
  const tsconfig = path.resolve(root, environment[TSCONFIG] ?? '');
  const request = {
    policy: environment[HEAD_POLICY_ENV] || undefined,
    values: {
      ...(await policyValues({ root, policy, layout, environment })),
      runnerTestPaths: layout.testGlobs.slice(listed.testGlobs.length),
    },
    exceptions: lintExceptions(policy.exceptions),
    emitsDecoratorMetadata: emitsMetadata(tsconfig),
  };
  return JSON.stringify(request, (_name, value: unknown) => value ?? null);
}
