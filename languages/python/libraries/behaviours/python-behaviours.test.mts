import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';
import { pythonBehaviours } from './python-behaviours.mts';

const LOAD_UNPICKLES = 'torch/load-unpickles-by-default';
const roots: string[] = [];

function declaredFor(files: Record<string, string>): string | undefined {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-python-behaviours-'));
  roots.push(root);
  writeFiles(root, files);
  return pythonBehaviours(root)[LOAD_UNPICKLES]?.declared;
}

function lockOf(...versions: string[]): string {
  return versions
    .map((version) => `[[package]]\nname = "torch"\nversion = "${version}"\nsource = {}\n`)
    .join('\n');
}

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('the versions a Python project states', () => {
  it('come with the library and the versions that behave this way', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-python-behaviours-'));
    roots.push(root);
    expect(pythonBehaviours(root)[LOAD_UNPICKLES]).toEqual({
      library: 'torch',
      spans: [{ from: [0, 0, 0], before: [2, 6, 0] }],
      declared: 'unknown',
    });
  });

  it.each([
    ['torch==2.5.1\n', 'holds'],
    ['torch[opt] >=2.1,<2.6 ; python_version < "3.13"  # pinned\n', 'holds'],
    ['Torch==2.5.1+cu121 --hash=sha256:00\n', 'holds'],
    ['torch (<2.6)\n', 'holds'],
    ['torch>=2.6\n', 'differs'],
    ['torch>=2.0\n', 'unknown'],
    ['torch\n', 'unknown'],
    ['torch @ https://example.com/torch-2.5.1.whl\n', 'unknown'],
    ['torch==2.2.0; python_version < "3.9"\ntorch==2.7.0; python_version >= "3.9"\n', 'unknown'],
    ['torchvision==0.20.1\n', 'unknown'],
  ])('are read from the requirement %j', (requirement, answer) => {
    expect(declaredFor({ 'requirements.txt': requirement })).toBe(answer);
  });

  it.each([
    ['[project]\nname = "a"\ndependencies = ["torch~=2.5.0"]\n', 'holds'],
    ['[tool.poetry.dependencies]\ntorch = "~2.5"\n', 'holds'],
    ['[tool.poetry.dependencies]\ntorch = { version = "2.5.1", source = "cpu" }\n', 'holds'],
    ['[tool.poetry.dependencies]\ntorch = "^2.5"\n', 'unknown'],
    ['[tool.poetry.dependencies]\ntorch = { git = "https://example.com/a.git" }\n', 'unknown'],
    ['[tool.poetry.dependencies]\ntorch = [{ version = "2.5.1", python = "<3.9" }]\n', 'unknown'],
  ])('are read from pyproject.toml %j', (pyproject, answer) => {
    expect(declaredFor({ 'pyproject.toml': pyproject })).toBe(answer);
  });

  it('come from the lock file before the declared range', () => {
    const pyproject = '[project]\nname = "a"\ndependencies = ["torch>=2.0"]\n';
    const answers = [lockOf('2.5.1'), lockOf('2.5.1', '2.5.1+cpu'), lockOf('2.7.0')].map((lock) =>
      declaredFor({ 'pyproject.toml': pyproject, 'uv.lock': lock }),
    );
    expect(answers).toEqual(['holds', 'holds', 'differs']);
    expect(declaredFor({ 'poetry.lock': lockOf('2.5.1', '2.7.0') })).toBe('unknown');
    expect(declaredFor({ 'pdm.lock': lockOf('2.5.1').replaceAll('\n', '\r\n') })).toBe('holds');
  });

  it('come from pinned requirements before looser entries', () => {
    const loose = '[project]\nname = "a"\ndependencies = ["torch>=2.0"]\n';
    const pinned = 'torch[opt]==2.5.1 \\\n    --hash=sha256:00\n    # via -r requirements.in\n';
    expect(declaredFor({ 'requirements.in': 'torch\n', 'requirements.txt': pinned })).toBe('holds');
    expect(declaredFor({ 'pyproject.toml': loose, 'requirements.txt': pinned })).toBe('holds');
  });

  it('narrow each other down, and an entry without versions changes nothing', () => {
    const source = '[tool.poetry.dependencies]\ntorch = { source = "pytorch" }\n';
    const project = (range: string): string =>
      `[project]\nname = "a"\ndependencies = ["torch${range}"]\n${source}`;
    expect(declaredFor({ 'pyproject.toml': project('>=2.5,<2.6') })).toBe('holds');
    expect(
      declaredFor({ 'pyproject.toml': project('>=2.0'), 'requirements-dev.txt': 'torch<2.6\n' }),
    ).toBe('holds');
    expect(
      declaredFor({ 'pyproject.toml': project('>=2.6'), 'requirements-dev.txt': 'torch<2.6\n' }),
    ).toBe('unknown');
  });

  it('come from an older poetry.lock with fields between name and version', () => {
    const lock =
      '[[package]]\ncategory = "main"\nname = "torch"\noptional = false\n' +
      'python-versions = ">=3.7"\nversion = "1.4.0"\n';
    expect(declaredFor({ 'poetry.lock': lock })).toBe('holds');
    const other = '[[package]]\nname = "torch"\n\n[[package]]\nname = "a"\nversion = "2.5.1"\n';
    expect(declaredFor({ 'poetry.lock': other })).toBe('unknown');
  });

  it('come from Pipfile.lock, and an unreadable one says nothing', () => {
    const lock = { _meta: { requires: {} }, default: { torch: { version: '==2.5.1' } } };
    expect(declaredFor({ 'Pipfile.lock': JSON.stringify(lock) })).toBe('holds');
    expect(declaredFor({ 'Pipfile.lock': `\uFEFF${JSON.stringify(lock)}` })).toBe('holds');
    expect(declaredFor({ 'Pipfile.lock': '{"default": {"torch"' })).toBe('unknown');
    expect(declaredFor({ 'Pipfile.lock': '{"default": {"torch": {"path": "."}}}' })).toBe(
      'unknown',
    );
  });
});
