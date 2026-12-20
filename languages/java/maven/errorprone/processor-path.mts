import { createHash } from 'node:crypto';
import path from 'node:path';
import type { CompilerSettings } from '../compile-sets/compiler-types.mts';
import type { ToolClasspaths } from '../typed/kotlin-types.mts';

const OWN_JARS = /^(?:error_prone_|nullaway-)/u;
const NAME_HASH_LENGTH = 16;

export function processorTool(
  compiler: Pick<CompilerSettings, 'processorPaths' | 'processorRepositories'>,
):
  | {
      readonly name: string;
      readonly coordinates: string[];
      readonly repositories?: string[];
    }
  | undefined {
  if (compiler.processorPaths === undefined || compiler.processorPaths.length === 0) {
    return undefined;
  }
  const repositories = compiler.processorRepositories ?? [];
  const key = createHash('sha256')
    .update([...compiler.processorPaths, ...repositories].join('\n'))
    .digest('hex');
  return {
    name: `processors-${key.slice(0, NAME_HASH_LENGTH)}`,
    coordinates: compiler.processorPaths,
    ...(repositories.length === 0 ? {} : { repositories }),
  };
}

function declaredProcessors(
  configured: { readonly name: string } | undefined,
  tools: ToolClasspaths,
): readonly string[] {
  return configured === undefined ? [] : (tools[configured.name] ?? []);
}

export function processorPath(
  classpath: readonly string[],
  compiler: Pick<CompilerSettings, 'processorPaths' | 'processorRepositories' | 'proc'>,
  tools: ToolClasspaths,
): readonly string[] {
  if (compiler.proc === 'none') {
    return [];
  }
  const configured = processorTool(compiler);
  const found =
    compiler.processorPaths === undefined ? classpath : declaredProcessors(configured, tools);
  return found.filter((entry) => !OWN_JARS.test(path.basename(entry)));
}
