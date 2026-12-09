import { describe, expect, it } from 'vitest';
import { nestedCheckout, useGitCheckouts } from '../../diff/git/test-support/git-checkout.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import {
  THRESHOLD_KEYS,
  validateFactRuleSettings,
  validateThresholds,
} from '../../../shared/config.mts';
import { loadConfig } from '../config.mts';
import { validateConfig } from '../validate.mts';

const { gitCheckout } = useGitCheckouts();
const { temporaryRoot } = useGitFixtures();

function project(config: object, files: readonly string[]): string {
  const root = temporaryRoot('nitpicker-config-');
  writeFiles(root, {
    'nitpicker.config.json': JSON.stringify(config),
    ...Object.fromEntries(files.map((file) => [file, 'export {};\n'])),
  });
  return root;
}

function unanalyzed(file: string): Error {
  return new Error(
    `nitpicker.config.json: "preset": "javascript" does not analyze .tsx files, and ${file} is one. ` +
      'Use "preset": "typescript", which reads them, or list the path in "exclude".',
  );
}

describe('config checks that need the project', () => {
  it.each(['HEAD', '@'])('rejects "base": "%s" as a comparison with itself', (base) => {
    expect(() => validateConfig({ base })).toThrow(
      new Error(
        `nitpicker.config.json: "base" cannot be "${base}": the change would be compared with itself. ` +
          'Name a branch such as "origin/main", or pass --base <ref>.',
      ),
    );
    expect(validateConfig({ base: 'origin/main' })).toEqual({ base: 'origin/main' });
  });

  it.each(['src/App.tsx', 'test/ui/View.tsx'])(
    'rejects the javascript preset when %s would go unanalyzed',
    (file) => {
      const root = project({ preset: 'javascript' }, [file, 'src/a.js']);
      expect(() => loadConfig(root)).toThrow(unanalyzed(file));
    },
  );

  it('accepts the javascript preset for .ts files, an excluded .tsx file and other presets', () => {
    const javascript = { preset: 'javascript' };
    expect(loadConfig(project(javascript, ['src/a.js', 'src/b.ts', 'src/c.jsx']))).toEqual(
      javascript,
    );
    const excluded = { preset: 'javascript', exclude: ['src/legacy/**'] };
    expect(loadConfig(project(excluded, ['src/legacy/Old.tsx']))).toEqual(excluded);
    const typescript = { preset: 'typescript' };
    expect(loadConfig(project(typescript, ['src/App.tsx']))).toEqual(typescript);
  });

  it('looks in the configured roots, not only in src', () => {
    const config = { preset: 'javascript', layout: { sourceRoots: ['lib'] } };
    expect(() => loadConfig(project(config, ['lib/deep/View.tsx']))).toThrow(
      unanalyzed('lib/deep/View.tsx'),
    );
    expect(loadConfig(project(config, ['src/View.tsx']))).toEqual(config);
  });

  it('does not read .tsx files in git-ignored folders or nested checkouts', () => {
    const view = { 'src/View.tsx': 'export {};\n' };
    const files = {
      'nitpicker.config.json': '{"preset":"javascript"}',
      'src/a.js': 'export {};\n',
      ...nestedCheckout('src/agent', view),
      'src/generated/View.tsx': 'export {};\n',
    };

    expect(loadConfig(gitCheckout(files, ['src/generated/']))).toEqual({ preset: 'javascript' });
    expect(() => loadConfig(gitCheckout({ ...files, ...view }, ['src/generated/']))).toThrow(
      unanalyzed('src/View.tsx'),
    );
  });
});

describe('threshold and fact setting validation', () => {
  it('rejects thresholds that are not an object', () => {
    expect(() => {
      validateThresholds(3);
    }).toThrow(new Error('nitpicker.config.json: "thresholds" must be an object'));
  });

  it.each([
    [{ fileLines: 0 }, '"thresholds.fileLines" must be a positive number'],
    [{ fileLines: 'many' }, '"thresholds.fileLines" must be a positive number'],
    [{ lineLength: 80.5 }, '"thresholds.lineLength" must be a whole number'],
  ])('rejects the invalid threshold value %j', (thresholds, message) => {
    expect(() => {
      validateThresholds(thresholds);
    }).toThrow(new Error(`nitpicker.config.json: ${message}`));
  });

  it('accepts a fractional value for a threshold that is not a whole number', () => {
    expect(() => {
      validateThresholds({ unitTestSeconds: 1.5 });
    }).not.toThrow();
  });

  it('rejects an unknown threshold name', () => {
    expect(() => {
      validateThresholds({ zzzzzz: 1 });
    }).toThrow(
      new Error(
        'nitpicker.config.json: unknown threshold "zzzzzz". Allowed thresholds: ' +
          THRESHOLD_KEYS.join(', '),
      ),
    );
  });

  it('rejects a threshold the preset does not support', () => {
    expect(() => {
      validateThresholds({ inheritanceDepth: 2 }, 'go');
    }).toThrow(
      new Error(
        'nitpicker.config.json: "thresholds.inheritanceDepth" is only supported with "preset": ' +
          '"typescript", "javascript", "java", "kotlin", "python"',
      ),
    );
  });

  it('rejects a fact setting the preset does not run', () => {
    expect(() => {
      validateFactRuleSettings({ preset: 'cobol', testConsole: {} });
    }).toThrow(
      new Error(
        'nitpicker.config.json: "testConsole" is not supported with "preset": "cobol": ' +
          'it configures test-console-output, which the cobol preset does not run yet. Remove it',
      ),
    );
  });
});
