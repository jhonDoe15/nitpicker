import { spawnSync, type SpawnSyncReturns } from 'node:child_process';
import { mkdirSync, mkdtempSync, realpathSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { INIT_SCRIPT } from '../../../catalog/java-build.mts';
import { GRADLE_STEP_TIMEOUT_MS } from '../../test-support/gradle-e2e.mts';
import { JOBS } from './jobs-sources.mts';

export function writeJobsProject(prefix: string, files: Readonly<Record<string, string>>): string {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), prefix)));
  const all = {
    'settings.gradle': "rootProject.name = 'jobs'\n",
    'src/main/java/demo/Jobs.java': JOBS,
    ...files,
  };
  for (const [file, content] of Object.entries(all)) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), content);
  }
  return root;
}

export function runInitScriptGradle(
  gradle: string,
  root: string,
  ...tasks: readonly string[]
): SpawnSyncReturns<string> {
  return runInitScriptGradleWith(process.env, gradle, root, ...tasks);
}

export function runInitScriptGradleWith(
  environment: NodeJS.ProcessEnv,
  gradle: string,
  root: string,
  ...tasks: readonly string[]
): SpawnSyncReturns<string> {
  return spawnSync(
    gradle,
    ['--console=plain', '--quiet', '--no-configuration-cache', '-I', INIT_SCRIPT, ...tasks],
    { cwd: root, encoding: 'utf8', timeout: GRADLE_STEP_TIMEOUT_MS, env: environment },
  );
}
