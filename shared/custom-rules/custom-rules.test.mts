import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import {
  customRuleFiles,
  customRuleInputs,
  customRuleSources,
  customRulesFact,
  missingFromSnapshot,
  withSelectedJavaAnalyzer,
  RULES_FOLDER,
} from './rule-files.mts';
import { CUSTOM_RULES_ANALYZER, ignoredRulesNotes, validateCustomRules } from './settings.mts';

const parent = mkdtempSync(path.join(tmpdir(), 'nitpicker-custom-rules-'));

afterAll(() => {
  rmSync(parent, { recursive: true, force: true });
});

function project(files: Readonly<Record<string, string | undefined>>): string {
  const root = mkdtempSync(path.join(parent, 'project-'));
  for (const [file, text] of Object.entries(files)) {
    if (text === undefined) {
      continue;
    }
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
      RULES_FOLDER,
      'rules/c.json',
    ]);
    expect(customRuleFiles(root, customRuleSources(root, ['rules/c.json']))).toEqual([
      '.nitpicker/rules/a.yaml',
      'rules/c.json',
    ]);
    expect(customRuleSources(project({ 'src/a.ts': '' }))).toEqual([]);
  });

  it('leaves out cache folders marked by CACHEDIR.TAG, as the engine does', () => {
    const root = project({
      '.nitpicker/rules/plugin/rule.yaml': 'a',
      '.nitpicker/rules/plugin/target/CACHEDIR.TAG': 'Signature: 8a477f597d28d172789f06886806bc55',
      '.nitpicker/rules/plugin/target/.rustc_info.json': '{}',
      '.nitpicker/rules/plugin/target/release/fingerprint.json': '{}',
    });

    expect(customRuleFiles(root, [RULES_FOLDER])).toEqual(['.nitpicker/rules/plugin/rule.yaml']);
  });

  it('follows a linked folder, as the engine does', () => {
    const root = project({ 'shared/rules/a.yaml': 'a', '.nitpicker/rules/own.yaml': 'b' });
    symlinkSync(path.join(root, 'shared/rules'), path.join(root, '.nitpicker/rules/linked'));

    expect(customRuleFiles(root, [RULES_FOLDER])).toEqual([
      '.nitpicker/rules/linked/a.yaml',
      '.nitpicker/rules/own.yaml',
    ]);
  });

  it('puts a digest of the rule files in the head policy that changes with any of them', () => {
    const root = project({ '.nitpicker/rules/a.yaml': 'a' });
    const before = customRulesFact(root, undefined, { preset: 'typescript' });
    writeFileSync(path.join(root, '.nitpicker/rules/a.yaml'), 'changed');

    expect(before.customRules?.sources).toEqual([RULES_FOLDER]);
    expect(before.customRules?.languages).toEqual(['typescript', 'javascript']);
    expect(customRulesFact(root, undefined, { preset: 'java' }).customRules?.languages).toEqual([
      'java',
    ]);
    expect(customRulesFact(root, undefined, { preset: 'kotlin' })).toEqual({});
    expect(customRulesFact(root, undefined, { preset: 'typescript' }).customRules?.digest).not.toBe(
      before.customRules?.digest,
    );
    expect(customRulesFact(project({}), undefined, { preset: 'typescript' })).toEqual({});
    expect(
      customRulesFact(root, ['missing.yaml'], { preset: 'typescript' }).customRules?.sources,
    ).toEqual([RULES_FOLDER, 'missing.yaml']);
  });

  it('hands the java rules to the Java analyzer unless the project disables it or the custom rules', () => {
    const root = project({ '.nitpicker/rules/a.yaml': 'a' });

    expect(customRulesFact(root, undefined, { preset: 'java' }).customRules?.javaAnalyzer).toBe(
      true,
    );
    expect(
      customRulesFact(root, undefined, { preset: 'java', disabled: ['java'] }).customRules,
    ).not.toHaveProperty('javaAnalyzer');
    expect(
      customRulesFact(root, undefined, { preset: 'java', disabled: [CUSTOM_RULES_ANALYZER] })
        .customRules,
    ).not.toHaveProperty('javaAnalyzer');
    expect(
      customRulesFact(root, undefined, { preset: 'typescript' }).customRules,
    ).not.toHaveProperty('javaAnalyzer');
  });

  it('drops the Java analyzer hand-off when the run selects analyzers without the Java analyzer', () => {
    const root = project({ '.nitpicker/rules/a.yaml': 'a' });
    const policy = customRulesFact(root, undefined, { preset: 'java' });

    expect(
      withSelectedJavaAnalyzer(policy, [CUSTOM_RULES_ANALYZER]).customRules,
    ).not.toHaveProperty('javaAnalyzer');
    expect(withSelectedJavaAnalyzer(policy, [CUSTOM_RULES_ANALYZER, 'java'])).toBe(policy);
    expect(withSelectedJavaAnalyzer({}, [])).toEqual({});
  });

  it('names the rule files the working tree has and the judged snapshot does not', () => {
    const live = project({
      '.nitpicker/rules/a.yaml': 'a',
      '.nitpicker/rules/b.yaml': 'b',
      'more/c.yaml': 'c',
    });
    const snapshot = project({ '.nitpicker/rules/a.yaml': 'a' });

    expect(missingFromSnapshot(live, snapshot, [RULES_FOLDER, 'more'])).toEqual([
      '.nitpicker/rules/b.yaml',
      'more/c.yaml',
    ]);
    expect(missingFromSnapshot(live, live, [RULES_FOLDER, 'more'])).toEqual([]);
  });

  it('counts the plugins rule files name in the digest and the snapshot check', () => {
    const files = {
      '.nitpicker/rules/a.yaml': "id: a\n'plugin' : './checks/a.wasm' # comment\n",
      '.nitpicker/rules/b.json': '{ "id": "b", "plugin": "../plugins\\/b.wasm" }',
      '.nitpicker/rules/broken.yaml': 'id: broken\nplugin: [./checks/broken.wasm\n',
      '.nitpicker/rules/checks/a.wasm': 'a',
      '.nitpicker/plugins/b.wasm': 'b',
    };
    const live = project(files);
    const before = customRulesFact(live, undefined, { preset: 'typescript' }).customRules?.digest;
    writeFileSync(path.join(live, '.nitpicker/plugins/b.wasm'), 'changed');

    expect(customRuleInputs(live, [RULES_FOLDER])).toEqual([
      '.nitpicker/plugins/b.wasm',
      '.nitpicker/rules/a.yaml',
      '.nitpicker/rules/b.json',
      '.nitpicker/rules/broken.yaml',
      '.nitpicker/rules/checks/a.wasm',
    ]);
    expect(customRulesFact(live, undefined, { preset: 'typescript' }).customRules?.digest).not.toBe(
      before,
    );
    const snapshot = project({ ...files, '.nitpicker/plugins/b.wasm': undefined });
    expect(missingFromSnapshot(live, snapshot, [RULES_FOLDER])).toEqual([
      '.nitpicker/plugins/b.wasm',
    ]);
  });

  it('says when a preset does not read the rule folder', () => {
    const root = project({ '.nitpicker/rules/a.yaml': 'a' });

    expect(ignoredRulesNotes('kotlin', root)).toEqual([
      '.nitpicker/rules/ is not read with the kotlin preset: custom rule files run with the ' +
        'typescript, javascript and java presets.',
    ]);
    expect(ignoredRulesNotes('java', root)).toEqual([]);
    expect(ignoredRulesNotes('go', project({}))).toEqual([]);
  });

  it('takes customRules as rule files or folders inside the project, for TypeScript, JavaScript and Java', () => {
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
    }).not.toThrow();
    expect(() => {
      validateCustomRules(['rules'], 'customRules', 'kotlin');
    }).toThrow('typescript, javascript and java presets only');
  });
});
