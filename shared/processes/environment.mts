import module from 'node:module';
import { tmpdir } from 'node:os';
import path from 'node:path';

export type Environment = Readonly<Record<string, string | undefined>>;

function compileCacheFolder(): string {
  return path.join(tmpdir(), 'nitpicker-node-compile-cache');
}

export function withCompileCache(environment: Environment | undefined): Environment {
  return { NODE_COMPILE_CACHE: compileCacheFolder(), ...environment };
}

type CompileCache = {
  readonly enableCompileCache?: ((folder: string) => unknown) | undefined;
};

/** Keeps the compiled modules of this process for the next one, unless Node was given a folder of its own. */
export function enableCompileCache(runtime: CompileCache = module): void {
  runtime.enableCompileCache?.(compileCacheFolder());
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
