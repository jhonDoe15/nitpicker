import path from 'node:path';
import { readHeadPolicyFile } from '../../../../../../shared/head-policy.mts';
import { isIntegrationTestFor } from '../../rules/test-runtime/assertions/no-raised-test-timeout.mts';
import {
  timeoutLimits,
  timeoutPolicy,
  type TimeoutLimits,
} from '../../rules/test-runtime/processes/timeouts/timeout-policy.mts';
import type { EngineRule, FactProject } from '../typed/rule-facts.mts';

function limitsFor(
  filename: string,
  project: FactProject,
  integration: (file: string, policy: Readonly<Record<string, unknown>>) => boolean,
): TimeoutLimits {
  const policy = timeoutPolicy({
    nitpickerTestTimeoutPolicy: readHeadPolicyFile(project.environment),
  });
  const file = path.relative(project.root, filename).replaceAll('\\', '/');
  return timeoutLimits(policy, file, integration(file, policy));
}

export const TIMEOUT_ENGINE_RULES: readonly (readonly [string, EngineRule])[] = [
  [
    'no-raised-test-timeout',
    {
      facts: (filename, _options, project) => {
        const limits = limitsFor(filename, project, isIntegrationTestFor);
        return {
          'test-ceiling': String(limits.testDeclarationCeilingMs),
          'hook-ceiling': String(limits.hookDeclarationCeilingMs),
        };
      },
    },
  ],
  [
    'require-test-process-timeout',
    {
      facts: (filename, _options, project) => ({
        timeout: String(limitsFor(filename, project, () => false).testDeclarationCeilingMs),
      }),
    },
  ],
];
