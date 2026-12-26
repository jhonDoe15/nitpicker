import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { checked, ok, versionFound } from '../../../core/doctor/doctor-checks.mts';
import type { DoctorCheck, DoctorProject } from '../../../core/doctor/doctor-types.mts';
import {
  MINIMUM_NODE,
  OLDEST_DRIVEN_TYPESCRIPT,
  supportsRedirect,
} from '../typescript-api/api-redirect.mts';
import { versionDifference } from '../../../shared/support/versions.mts';
import { ancestorDirectories } from '../../../shared/filesystem.mts';
import { SUPPORT, type SupportId } from '../../../shared/support/support-table.mts';
import { fieldOf, optionalText, parseJson, textOf } from '../../../shared/values/readers.mts';
import { runsProjectTests } from '../preset/diff/configured-analyzers.mts';
import { testRunnerFor } from '../preset/test-runner/detect-runner.mts';

type CheckedPackage = SupportId & ('typescript' | 'vitest' | 'jest' | 'mocha');

const RUNNERS = ['vitest', 'jest', 'mocha'] satisfies CheckedPackage[];

function needsNewerNode(version: string): boolean {
  return !supportsRedirect() && versionDifference(version, OLDEST_DRIVEN_TYPESCRIPT) < 0;
}

function packageCheck(projectRoot: string, name: CheckedPackage): readonly DoctorCheck[] {
  const manifest = ancestorDirectories(projectRoot)
    .map((folder) => path.join(folder, 'node_modules', name, 'package.json'))
    .find((file) => existsSync(file));
  if (manifest === undefined) {
    return [];
  }
  return [
    checked(SUPPORT[name].name, undefined, () => {
      const version = textOf(fieldOf(parseJson(readFileSync(manifest, 'utf8')), 'version'));
      const detected = { version, at: path.dirname(manifest) };
      return name === 'typescript' && needsNewerNode(version)
        ? {
            status: 'problem',
            found: `${version} (${detected.at}); below ${OLDEST_DRIVEN_TYPESCRIPT} nitpicker needs Node.js ${MINIMUM_NODE.join('.')} or newer`,
          }
        : versionFound(name, detected);
    }),
  ];
}

function runnerCheck({ projectRoot, config, analyzers }: DoctorProject): readonly DoctorCheck[] {
  if (analyzers !== undefined && ![...analyzers].some((name) => runsProjectTests(name))) {
    return [];
  }
  let runner = '';
  const found = checked('test runner', '"tools.tests.runner" in the config', () => {
    runner = testRunnerFor(projectRoot, optionalText(config.tools?.tests?.runner)).runner;
    return ok(runner);
  });
  const checkedRunner = RUNNERS.find((name) => name === runner);
  if (checkedRunner === undefined) {
    return [found];
  }
  return [found, ...packageCheck(projectRoot, checkedRunner)];
}

export function versionChecks(project: DoctorProject): readonly DoctorCheck[] {
  return [...packageCheck(project.projectRoot, 'typescript'), ...runnerCheck(project)];
}
