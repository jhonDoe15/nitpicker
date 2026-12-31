import { matchesPathGlob } from '../../../../../../shared/paths/path-glob/path-glob.mts';

/** Whether the file is an entry point that the rule's options name: a composition root whatever its own name. */
export function isEntryPoint(filename: string, entryPoints: readonly string[]): boolean {
  const file = filename.replaceAll('\\', '/');
  return entryPoints.some((glob) => matchesPathGlob(file, `**/${glob}`));
}
