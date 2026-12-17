import { tmpdir } from 'node:os';
import path from 'node:path';

export type Environment = Readonly<Record<string, string | undefined>>;

export function withCompileCache(environment: Environment | undefined): Environment {
  return {
    NODE_COMPILE_CACHE: path.join(tmpdir(), 'nitpicker-node-compile-cache'),
    ...environment,
  };
}

export function requiredSwitchCheck(
  name: string,
): (environment: Environment, reason: string, cause?: unknown) => void {
  return function checkNotRequired(environment, reason, cause) {
    if (environment[name] === 'required') {
      throw new Error(`${name}=required, but ${reason}`, { cause });
    }
  };
}

/** The environment's set variables, for a JSON message or a child that needs plain strings. */
export function definedEntries(environment: Environment): Record<string, string> {
  return Object.fromEntries(
    Object.entries(environment).filter(
      (entry): entry is [string, string] => entry[1] !== undefined,
    ),
  );
}
