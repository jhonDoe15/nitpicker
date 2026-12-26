import { existsSync } from 'node:fs';
import path from 'node:path';
import { detectedPreset } from '../../configuration/project-checks/preset-detection.mts';
import { inspectRepository } from '../plan/inspect.mts';
import { suggestedProjects } from '../plan/suggested-projects.mts';
import { existingConfig } from '../../init/files/config-file.mts';
import { frontendPairLayout } from './frontend-pair.mts';
import type { Member, MonorepoLayout } from '../../init/monorepo/monorepo-types.mts';

type PlanMember = {
  readonly path: string;
  readonly folder: string;
  readonly absolute: string;
  readonly preset: string;
  readonly overlay?: { readonly declared?: true } | undefined;
};

function declaresPreset(absolute: string): boolean {
  const existing = existingConfig(absolute);
  return existing.kind === 'parsed' && existing.config['preset'] !== undefined;
}

function planMember(project: PlanMember): Member {
  return {
    path: project.path,
    folder: project.folder,
    absolute: project.absolute,
    preset: project.preset,
    declared: project.overlay?.declared === true || declaresPreset(project.absolute),
  };
}

function holdsNoProject(root: string): boolean {
  return detectedPreset(root) === undefined && !existsSync(path.join(root, 'package.json'));
}

export function monorepoLayout(root: string, repository: string): MonorepoLayout | undefined {
  const { plan } = inspectRepository({ root, repositoryRoot: repository });
  if (plan !== undefined) {
    return { source: plan.source, members: plan.projects.map(planMember), entries: [] };
  }
  const paired = frontendPairLayout(root);
  if (paired !== undefined) {
    return paired;
  }
  const entries = holdsNoProject(root) ? suggestedProjects(root) : [];
  if (entries.length === 0) {
    return undefined;
  }
  const members = entries.map(({ path: folder, preset }) => ({
    path: folder,
    folder,
    absolute: path.join(root, folder),
    preset,
    declared: true,
  }));
  return {
    source: 'suggested',
    members,
    entries: entries.map(({ path: p, preset }) => ({ path: p, preset })),
  };
}
