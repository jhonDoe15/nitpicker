import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

export const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const GRADLE_9 = '9.5.1';
const fixture = path.join(import.meta.dirname, '../../../fixtures/gradle-project');
const temporary: string[] = [];

export function projectCopy(prefix: string): string {
  const root = mkdtempSync(path.join(tmpdir(), prefix));
  temporary.push(root);
  cpSync(fixture, root, { recursive: true });
  return root;
}

export function removeProjectCopies(): void {
  for (const root of temporary.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
}

export function withGradle9Wrapper(project: string): string {
  const result = spawnSync(
    gradle,
    ['--quiet', '--no-configuration-cache', 'wrapper', '--gradle-version', GRADLE_9],
    { cwd: project, encoding: 'utf8', timeout: 120_000 },
  );
  if (result.status !== 0) {
    throw new Error(`gradle wrapper failed:\n${result.stdout}${result.stderr}`);
  }
  return project;
}
