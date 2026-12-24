import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { loadConfig } from '../config.mts';
import { markerFilesIn } from './project-markers.mts';

const { temporaryRoot } = useGitFixtures();

function project(preset: string, files: Readonly<Record<string, string>>): string {
  const root = temporaryRoot('nitpicker-project-markers-');
  writeFiles(root, { 'nitpicker.config.json': JSON.stringify({ preset }), ...files });
  return root;
}

const JVM_FILES = 'pom.xml, build.gradle, build.gradle.kts, settings.gradle or settings.gradle.kts';
const PYTHON_FILES = 'pyproject.toml, setup.py, setup.cfg, Pipfile, requirements.txt or .py file';

function missing(preset: string, root: string, files: string): string {
  return (
    `nitpicker.config.json: "preset" is "${preset}", but ${root} has no ${files}. ` +
    `Run nitpicker from the project's folder, or fix "preset".`
  );
}

describe('the preset against the build files of its folder', () => {
  it.each([
    ['java', JVM_FILES],
    ['kotlin', JVM_FILES],
    ['python', PYTHON_FILES],
    ['go', 'go.mod'],
  ])('rejects "%s" in a folder without its build files', (preset, files) => {
    const root = project(preset, {
      'README.md': '# app',
      'node_modules/pkg/tool.py': '',
      'venv/lib/site.py': '',
      '.tox/run.py': '',
      'build/lib/gen.py': '',
    });
    expect(() => loadConfig(root)).toThrow(missing(preset, root, files));
  });

  it.each([
    ['java', 'pom.xml'],
    ['java', 'settings.gradle.kts'],
    ['kotlin', 'build.gradle.kts'],
    ['python', 'pyproject.toml'],
    ['python', 'requirements.txt'],
    ['python', 'scripts/tool.py'],
    ['go', 'go.mod'],
  ])('accepts "%s" with %s', (preset, file) => {
    const root = project(preset, { [file]: '' });
    expect(loadConfig(root).preset).toBe(preset);
  });

  it.each(['typescript', 'javascript'])('leaves the %s preset alone', (preset) => {
    expect(loadConfig(project(preset, {})).preset).toBe(preset);
  });
});

describe('marker files of a project', () => {
  it('counts only the files that exist inside its folder', () => {
    const root = project('python', { 'setup.py': '' });

    expect(markerFilesIn(path.join(root, '.'), ['setup.py', '../outside', 'Pipfile'])).toEqual([
      'setup.py',
    ]);
  });
});
