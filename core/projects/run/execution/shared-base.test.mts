import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import type { ProjectRow } from '../../project-types.mts';
import { sharingProjects } from './shared-base.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-sharing-'));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function row(repoPath: string, files: readonly string[] = [], selected = true): ProjectRow {
  const absolute = path.join(root, repoPath);
  mkdirSync(absolute, { recursive: true });
  for (const file of files) {
    writeFileSync(path.join(absolute, file), '');
  }
  return {
    project: {
      path: repoPath,
      folder: repoPath,
      repoPath,
      absolute,
      overlay: undefined,
      preset: 'typescript',
      sharedFiles: [],
    },
    selection: { path: repoPath, selected },
  };
}

function sharing(rows: readonly ProjectRow[], changed: readonly string[] = []): string[] {
  return sharingProjects(rows, changed).map(({ path: folder }) => folder);
}

describe('projects that share the base checkout', () => {
  it('shares among selected projects that hold no other selected project', () => {
    expect(sharing([row('.'), row('web'), row('api'), row('docs', [], false)])).toEqual([
      'web',
      'api',
    ]);
  });
  it('keeps a Gradle project without its own settings out, since Gradle builds it from above', () => {
    expect(
      sharing([
        row('services/orders', ['build.gradle.kts']),
        row('services/billing', ['build.gradle', 'settings.gradle']),
        row('web'),
      ]),
    ).toEqual(['services/billing', 'web']);
  });
  it('keeps a Gradle build out when it includes a build outside its own folder', () => {
    const orders = row('services/orders', ['settings.gradle.kts']);
    writeFileSync(
      path.join(orders.project.absolute, 'settings.gradle.kts'),
      'includeBuild("../shared")\n',
    );

    expect(sharing([orders, row('services/billing', ['settings.gradle']), row('web')])).toEqual([
      'services/billing',
      'web',
    ]);
  });
  it('shares nothing when the change edits dependency manifests, so each project prepares its own', () => {
    expect(sharing([row('web'), row('api')], ['api/package.json'])).toEqual([]);
    expect(sharing([row('web'), row('api')], ['pnpm-lock.yaml'])).toEqual([]);
    expect(sharing([row('web'), row('api')], ['api/src/index.ts'])).toEqual(['web', 'api']);
  });
  it('keeps a project out that lies in a git repository of its own', () => {
    const own = row('vendored', ['.git']);
    row('modules', ['.git']);

    expect(sharing([own, row('modules/deep/app'), row('web'), row('api')])).toEqual(['web', 'api']);
  });
  it('keeps a project out that is a link, which can lead into another repository', () => {
    row('vendor/other', ['.git']);
    row('vendor/other/app');
    symlinkSync(path.join(root, 'vendor/other/app'), path.join(root, 'shop'), 'junction');

    expect(sharing([row('shop'), row('web'), row('api')])).toEqual(['web', 'api']);
  });
  it('keeps a project out that lies under a linked folder', () => {
    row('vendor/group/app');
    symlinkSync(path.join(root, 'vendor/group'), path.join(root, 'linked'), 'junction');

    expect(sharing([row('linked/app'), row('web'), row('api')])).toEqual(['web', 'api']);
  });
  it('shares nothing when fewer than two projects could share', () => {
    expect(sharing([row('web'), row('web/admin')])).toEqual([]);
  });
});

describe('a build that includes one by an absolute path', () => {
  it('is left out of the sharing projects', () => {
    const elsewhere = path.join(root, 'elsewhere');
    const rows = [row('s1'), row('s2'), row('s3')];
    writeFileSync(path.join(root, 's3', 'settings.gradle'), `includeBuild("${elsewhere}")\n`);

    expect(sharingProjects(rows, []).map(({ path: folder }) => folder)).toEqual(['s1', 's2']);
  });
});
