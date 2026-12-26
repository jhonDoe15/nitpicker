import { existsSync } from 'node:fs';
import path from 'node:path';
import {
  detectedPreset,
  scriptProjectPreset,
} from '../../configuration/project-checks/preset-detection.mts';
import { existingConfig } from '../../init/files/config-file.mts';
import { WEB_SOURCE_FOLDERS } from '../plan/project-entry.mts';
import type { MonorepoLayout, ProjectEntry } from '../../init/monorepo/monorepo-types.mts';

const JVM_PRESETS = new Set(['java', 'kotlin']);

function setsNoProject(root: string): boolean {
  const existing = existingConfig(root);
  return (
    existing.kind === 'missing' ||
    (existing.kind === 'parsed' &&
      existing.config['preset'] === undefined &&
      existing.config['projects'] === undefined)
  );
}

function frontendEntry(root: string): ProjectEntry | undefined {
  for (const folder of WEB_SOURCE_FOLDERS) {
    const config = { layout: { sourceRoots: [folder] } };
    const preset = existsSync(path.join(root, folder))
      ? scriptProjectPreset(config, root)
      : undefined;
    if (preset !== undefined) {
      return { path: '.', preset };
    }
  }
  return undefined;
}

function jvmEntry(root: string): ProjectEntry | undefined {
  const marker = detectedPreset(root);
  return marker !== undefined &&
    JVM_PRESETS.has(marker.preset) &&
    'javaSources' in marker &&
    (marker.javaSources || marker.kotlinSources)
    ? { path: '.', preset: marker.preset }
    : undefined;
}

export function frontendPairLayout(root: string): MonorepoLayout | undefined {
  const jvm = jvmEntry(root);
  if (jvm === undefined || !existsSync(path.join(root, 'package.json')) || !setsNoProject(root)) {
    return undefined;
  }
  const frontend = frontendEntry(root);
  if (frontend === undefined) {
    return undefined;
  }
  const entries = [jvm, frontend];
  const members = entries.map(({ preset }) => ({
    path: `.@${preset}`,
    folder: '.',
    absolute: root,
    preset,
    declared: true,
  }));
  return { source: 'paired', members, entries };
}
