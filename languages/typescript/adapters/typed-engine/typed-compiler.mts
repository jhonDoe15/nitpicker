import { sharedTypedServer } from '../../../../shared/engine/typed-server/typed-server.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import { noteIfUnanswered, typedTools } from './typed-checks.mts';

export type TypedCompiler =
  | { readonly compiler: string; readonly server: string | undefined }
  | { readonly unavailable: string };

/** Where a runner of the engine finds the compiler it asks, or undefined, with a notice, when typed checks are off. */
export function typedCompiler(environment: Environment): TypedCompiler | undefined {
  const tools = typedTools({ environment });
  if (!('unavailable' in tools)) {
    return { compiler: tools.compiler, server: sharedTypedServer(environment) };
  }
  return noteIfUnanswered(tools) ? undefined : { unavailable: tools.unavailable };
}
