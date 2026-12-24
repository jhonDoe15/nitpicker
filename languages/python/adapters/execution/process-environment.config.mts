import type { Environment } from '../../../../shared/processes/environment.mts';

export function processEnvironment(variables: Environment = process.env): Environment {
  return variables;
}
