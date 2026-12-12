import { realpathSync } from 'node:fs';
import { loadConfig } from '../config.mts';
import { resolveProjectRoot } from '../project-checks/project-root.mts';
import type { ProjectOverlay } from '../../../shared/values/config-types.mts';
import { withLanguages } from '../../languages/language-table.mts';

type ProjectAt = {
  readonly currentProjectRoot?: string | undefined;
  readonly configOverlay?: ProjectOverlay | undefined;
};

type ProjectPreset = { readonly preset: string | undefined } | { readonly unreadable: unknown };

function presetAt({ currentProjectRoot, configOverlay }: ProjectAt): ProjectPreset {
  try {
    const root =
      currentProjectRoot === undefined ? resolveProjectRoot() : realpathSync(currentProjectRoot);
    return { preset: loadConfig(root, { overlay: configOverlay }).preset };
  } catch (error) {
    return { unreadable: error };
  }
}

/**
 * Runs a command of one project once its preset's language is loaded. A config that cannot be
 * read loads nothing, so that the command itself reports why.
 */
export function withProjectLanguage<T>(project: ProjectAt, run: () => T): T | Promise<Awaited<T>> {
  const found = presetAt(project);
  return withLanguages(['preset' in found ? found.preset : undefined], run);
}
