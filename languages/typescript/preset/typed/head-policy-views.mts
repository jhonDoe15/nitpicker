import { resolveJscpdPolicy } from '../../../../core/tooling/jscpd/config.mts';
import { readHeadPolicyFile } from '../../../../shared/head-policy.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import type { HeadPolicyFile, ToolSettings } from './head-policy-types.mts';

function isToolSettings(value: unknown): value is ToolSettings {
  return typeof value === 'object' && value !== null;
}
export const readPolicyFile: (environment: Environment) => HeadPolicyFile = readHeadPolicyFile;
export function jscpdPolicy(
  settings: ToolSettings | undefined,
  projectRoot: string,
): ToolSettings | undefined {
  const resolved = resolveJscpdPolicy(settings, projectRoot);
  return isToolSettings(resolved) ? resolved : undefined;
}
