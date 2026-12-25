import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { unbuiltTopBuildNote } from './unbuilt-top-build.mts';

const roots: string[] = [];
const NO_TASK = new Error("Task 'nitpickerJava' not found in root project 'demo'.");

function project(files: Readonly<Record<string, string>>): string {
  const root = mkdtempSync(path.join(os.tmpdir(), 'unbuilt-top-'));
  roots.push(root);
  const all = {
    'settings.gradle': "includeBuild 'svc'\n",
    'svc/settings.gradle': '',
    'svc/src/main/java/App.java': 'class App {}\n',
    ...files,
  };
  for (const [file, text] of Object.entries(all)) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), text);
  }
  return root;
}

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('a top build without a Java project', () => {
  it('is a note when only its folders made it a project', () => {
    expect(unbuiltTopBuildNote(NO_TASK, project({}), 'java')).toEqual({
      tool: 'java',
      message:
        'Not checked: the top Gradle build, since no project of it applies a Java or Kotlin ' +
        'plugin nitpicker can check. Java or Kotlin files outside its included builds are not checked.',
    });
  });

  it.each([
    ['it includes projects by name', { 'settings.gradle': "includeBuild 'svc'\ninclude 'app'\n" }],
    ['it has sources of its own', { 'src/main/java/A.java': 'class A {}\n' }],
    ['it has no included build', { 'settings.gradle': '' }],
  ])('stays a failure when %s', (_case, files) => {
    expect(unbuiltTopBuildNote(NO_TASK, project(files), 'java')).toBeUndefined();
  });

  it('stays a failure for any other Gradle error', () => {
    expect(unbuiltTopBuildNote(new Error('boom'), project({}), 'java')).toBeUndefined();
  });
});
