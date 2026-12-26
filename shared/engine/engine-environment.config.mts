import { AsyncLocalStorage } from 'node:async_hooks';
import type { EngineEnvironment as Environment } from './engine-run.mts';

const scopes = new AsyncLocalStorage<Environment>();

export function engineEnvironment(
  variables: Environment = scopes.getStore() ?? process.env,
): Environment {
  return variables;
}

export function withEngineEnvironment<Value>(environment: Environment, run: () => Value): Value {
  return scopes.run(environment, run);
}
