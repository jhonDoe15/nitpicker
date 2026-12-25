import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

const GRADLE_9 = '9.5.1';
const fixture = path.join(import.meta.dirname, '../../../fixtures/gradle-project');

export function projectCopies(): { copy(prefix: string): string; remove(): void } {
  const made: string[] = [];
  return {
    copy(prefix) {
      const root = mkdtempSync(path.join(tmpdir(), prefix));
      made.push(root);
      cpSync(fixture, root, { recursive: true });
      return root;
    },
    remove() {
      for (const root of made.splice(0)) {
        rmSync(root, { recursive: true, force: true });
      }
    },
  };
}

export function withGradle9Wrapper(gradle: string, project: string): string {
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
