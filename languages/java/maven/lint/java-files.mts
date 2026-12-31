import type { WithAnsweredSets } from '../compile-sets/answered-sets.mts';
import { projectFilesUnder } from '../../../../shared/project-files/project-files.mts';
import {
  type GeneratedLocation,
  analyzesGenerated,
  isGeneratedRoot,
} from '../generated/generated-roots.mts';
import { isFile } from '../../../../shared/filesystem.mts';

/**
 * The Java files of `roots`. Git often ignores generated code, so it is listed beside git when it is asked for, and
 * so are all files of a module that the build tool answered for, because the build tool does not ask git either.
 */
export function sourceFiles(
  module: GeneratedLocation & WithAnsweredSets,
  roots: readonly string[],
  configs: unknown,
): string[] {
  const everywhere = module.answered !== undefined;
  const generated = analyzesGenerated(configs);
  return roots
    .flatMap((root) =>
      javaFiles([root], {
        includeIgnored: everywhere || (generated && isGeneratedRoot(module, root)),
      }),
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
