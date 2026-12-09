import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { customRuleFiles, customRuleSources, customRulesFact } from './rule-files.mts';
import { validateCustomRules } from './settings.mts';

const parent = mkdtempSync(path.join(tmpdir(), 'nitpicker-custom-rules-'));

afterAll(() => {
  rmSync(parent, { recursive: true, force: true });
});

function project(files: Readonly<Record<string, string>>): string {
  const root = mkdtempSync(path.join(parent, 'project-'));
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(path.join(root, path.dirname(file)), { recursive: true });
    writeFileSync(path.join(root, file), text);
  }
  return root;
}

describe('custom rule files of a project', () => {
  it('reads .nitpicker/rules/ when it exists, then the configured entries', () => {
    const root = project({
      '.nitpicker/rules/a.yaml': 'a',
      '.nitpicker/rules/notes.md': 'not a rule',
      '.nitpicker/rules/.hidden/b.yaml': 'b',
      'rules/c.json': 'c',
    });

    expect(customRuleSources(root, ['rules/c.json', './rules/c.json'])).toEqual([
      '.nitpicker/rules',
      'rules/c.json',
    ]);
    expect(customRuleFiles(root, customRuleSources(root, ['rules/c.json']))).toEqual([
      '.nitpicker/rules/a.yaml',
      'rules/c.json',
    ]);
    expect(customRuleSources(project({ 'src/a.ts': '' }))).toEqual([]);
  });

  it('follows a linked folder, as the engine does', () => {
    const root = project({ 'shared/rules/a.yaml': 'a', '.nitpicker/rules/own.yaml': 'b' });
    symlinkSync(path.join(root, 'shared/rules'), path.join(root, '.nitpicker/rules/linked'));

    expect(customRuleFiles(root, ['.nitpicker/rules'])).toEqual([
      '.nitpicker/rules/linked/a.yaml',
      '.nitpicker/rules/own.yaml',
    ]);
  });

  it('puts a digest of the rule files in the head policy that changes with any of them', () => {
    const root = project({ '.nitpicker/rules/a.yaml': 'a' });
    const before = customRulesFact(root, undefined);
    writeFileSync(path.join(root, '.nitpicker/rules/a.yaml'), 'changed');

    expect(before.customRules?.sources).toEqual(['.nitpicker/rules']);
    expect(customRulesFact(root, undefined).customRules?.digest).not.toBe(
      before.customRules?.digest,
    );
    expect(customRulesFact(project({}), undefined)).toEqual({});
    expect(customRulesFact(root, ['missing.yaml']).customRules?.sources).toEqual([
      '.nitpicker/rules',
      'missing.yaml',
    ]);
  });

  it('takes customRules as rule files or folders inside the project, for TypeScript and JavaScript', () => {
    expect(() => {
      validateCustomRules(['rules'], 'customRules', undefined);
    }).not.toThrow();
    expect(() => {
      validateCustomRules(['rules'], 'customRules', 'javascript');
    }).not.toThrow();
    expect(() => {
      validateCustomRules([], 'customRules', 'typescript');
    }).toThrow('non-empty array');
    expect(() => {
      validateCustomRules('rules', 'customRules', 'typescript');
    }).toThrow('non-empty array');
    expect(() => {
      validateCustomRules(['../rules'], 'customRules', 'typescript');
    }).toThrow('path inside the project');
    expect(() => {
      validateCustomRules(['rules'], 'customRules', 'java');
    }).toThrow('typescript and javascript presets only');
  });
});
