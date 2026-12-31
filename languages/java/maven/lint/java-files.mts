import { projectFilesUnder } from '../../../../shared/project-files/project-files.mts';
import {
  type GeneratedLocation,
  analyzesGenerated,
  isGeneratedRoot,
} from '../generated/generated-roots.mts';
import { isFile } from '../../../../shared/filesystem.mts';

/** The Java files of `roots`. Git often ignores generated code, so it is listed beside git when it is asked for. */
export function sourceFiles(
  module: GeneratedLocation,
  roots: readonly string[],
  configs: unknown,
): string[] {
  const generated = analyzesGenerated(configs);
  return roots
    .flatMap((root) =>
      javaFiles([root], { includeIgnored: generated && isGeneratedRoot(module, root) }),
    )
    .sort();
}

export function javaFiles(
  roots: readonly string[],
  { includeIgnored = false }: { readonly includeIgnored?: boolean } = {},
): string[] {
  return roots
    .flatMap((root) => (isFile(root) ? [root] : projectFilesUnder(root, { includeIgnored })))
    .filter((file) => file.endsWith('.java'))
    .sort();
}
