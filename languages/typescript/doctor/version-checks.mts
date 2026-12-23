import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { checked, versionFound } from '../../../core/doctor/doctor-checks.mts';
import type { DoctorCheck } from '../../../core/doctor/doctor-types.mts';
import { ancestorDirectories } from '../../../shared/filesystem.mts';
import { SUPPORT } from '../../../shared/support/support-table.mts';
import { fieldOf, parseJson, textOf } from '../../../shared/values/readers.mts';

const PACKAGES = ['typescript', 'vitest', 'jest', 'mocha'] as const;

export function versionChecks(projectRoot: string): readonly DoctorCheck[] {
  return PACKAGES.flatMap((name) => {
    const manifest = ancestorDirectories(projectRoot)
      .map((folder) => path.join(folder, 'node_modules', name, 'package.json'))
      .find((file) => existsSync(file));
    return manifest === undefined
      ? []
      : [
          checked(SUPPORT[name].name, undefined, () => {
            const parsed = parseJson(readFileSync(manifest, 'utf8'));
            const version = textOf(fieldOf(parsed, 'version'));
            return versionFound(name, { version, at: path.dirname(manifest) });
          }),
        ];
  });
}
