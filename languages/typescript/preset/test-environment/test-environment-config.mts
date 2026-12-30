import type { Environments } from './typed/environment-types.mts';
import { TEST_ENVIRONMENTS_VARIABLE } from './files/environments.mts';

const UNKNOWN: Environments = { environment: undefined, scopes: [] };

const parseEnvironments: (text: string) => Environments | undefined = JSON.parse;

function parseVariable(text: string): { parsed: Environments | undefined } {
  try {
    return { parsed: parseEnvironments(text) };
  } catch {
    return { parsed: undefined };
  }
}

export function testEnvironmentsFromVariables(variables: NodeJS.ProcessEnv): Environments {
  const { parsed } = parseVariable(variables[TEST_ENVIRONMENTS_VARIABLE] ?? 'null');
  if (!Array.isArray(parsed?.scopes)) {
    return UNKNOWN;
  }
  return Array.isArray(parsed.aliases) ? parsed : { ...parsed, aliases: [] };
}
