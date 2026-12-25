import { rmSync } from 'node:fs';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import {
  type FindingView,
  createCleanProject,
  readReport,
  runNitpicker,
  viewFindings,
} from './test-support/clean-project.mts';
import { createGitTemplate } from '../../../../core/diff/git/test-support/git-repository.mts';

const fixtureRoot = path.join(import.meta.dirname, '../fixtures/react-project');
const FIXTURE_TIMEOUT_MS = 300_000;
const testRulePattern = /^(?:testing-library\/|nitpicker\/react-test-)/;

function rulesByFile(
  findings: readonly FindingView[],
  directory = 'src/',
): Record<string, string[]> {
  const rules: Record<string, string[]> = {};
  for (const { rule, path: file } of findings) {
    if (file.startsWith(directory)) {
      const name = path.basename(file, '.tsx');
      rules[name] = [...new Set([...(rules[name] ?? []), rule])].toSorted();
    }
  }
  return rules;
}

function testRulesByFile(findings: readonly FindingView[], directory = 'test/') {
  return rulesByFile(
    findings.filter(({ rule }) => testRulePattern.test(rule)),
    directory,
  );
}

function messageOf(findings: readonly FindingView[], rule: string): string | undefined {
  return findings.find((finding) => finding.rule === rule)?.message;
}

describe('the react-project fixture', () => {
  const temporaryRoots: string[] = [];
  let defaults: Awaited<ReturnType<typeof lintFindings>>;
  let withoutReact: Awaited<ReturnType<typeof lintFindings>>;
  let cssInJs: Awaited<ReturnType<typeof lintFindings>>;

  function commitProject(
    gitTemplateRoot: string,
    { manifest, config }: { manifest?: object; config?: object },
  ): string {
    const files = {
      ...(manifest === undefined ? {} : { 'package.json': JSON.stringify(manifest) }),
      ...(config === undefined ? {} : { 'nitpicker.config.json': JSON.stringify(config) }),
    };
    const root = createCleanProject({
      fixtureRoot,
      gitTemplateRoot,
      name: 'react-project',
      environment: process.env,
      files,
    });
    temporaryRoots.push(root);
    return root;
  }

  async function lintFindings(root: string) {
    const { exitCode } = await runNitpicker(root, [
      '--all',
      '--analyzer',
      'eslint-lint',
      '--output',
      path.join(root, 'reports/snapshot'),
    ]);
    return { exitCode, findings: viewFindings(readReport(root, 'reports/snapshot/findings.json')) };
  }

  beforeAll(async () => {
    const gitTemplateRoot = createGitTemplate();
    defaults = await lintFindings(commitProject(gitTemplateRoot, {}));
    withoutReact = await lintFindings(
      commitProject(gitTemplateRoot, {
        manifest: { private: true },
        config: {
          exceptions: [
            { rule: 'react-hooks/exhaustive-deps', paths: ['src/**'], reason: 'Legacy hooks' },
          ],
        },
      }),
    );
    cssInJs = await lintFindings(
      commitProject(gitTemplateRoot, { config: { react: { styling: 'css-in-js' } } }),
    );
  }, FIXTURE_TIMEOUT_MS);

  afterAll(() => {
    for (const root of temporaryRoots.splice(0)) {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it('flags each banned form with its rule, passes the allowed file and leaves tests without React alone', () => {
    const { exitCode, findings } = defaults;

    expect(testRulesByFile(findings)).toEqual({
      'container-query.test': ['testing-library/no-node-access'],
      'destructured-query.test': ['testing-library/prefer-screen-queries'],
      'fire-event.test': ['testing-library/prefer-user-event'],
      'hook-spy.test': ['nitpicker/react-test-no-implementation-details'],
      'internals.test': ['nitpicker/react-test-no-implementation-details'],
      'test-id.test': ['testing-library/no-test-id-queries'],
      'unawaited-event.test': ['testing-library/await-async-events'],
      'wrapper-container.test': ['testing-library/no-node-access'],
    });
    expect(testRulesByFile(findings, '__tests__/')).toEqual({
      'root-fire-event.test': ['testing-library/prefer-user-event'],
    });
    expect(testRulesByFile(findings, 'e2e/')).toEqual({
      'root-test-id.test': ['testing-library/no-test-id-queries'],
    });
    expect(
      findings.filter(
        ({ path: file, rule }) =>
          ['test/ui/snapshot.test.tsx', 'e2e/root-playwright.spec.ts', 'e2e/fixtures.ts'].includes(
            file,
          ) && /^(?:testing-library\/|nitpicker\/|no-empty-pattern$)/.test(rule),
      ),
    ).toEqual([]);
    expect(rulesByFile(findings)).toEqual({
      'class-component': ['react-x/no-class-component'],
      'conditional-hook': ['react-hooks/rules-of-hooks'],
      'derived-state': ['nitpicker/react-no-effect-derived-state'],
      'effect-fetch': [
        'nitpicker/no-unhandled-void-promise',
        'nitpicker/react-no-effect-data-fetching',
      ],
      inaccessible: [
        'jsx-a11y/alt-text',
        'jsx-a11y/click-events-have-key-events',
        'jsx-a11y/no-noninteractive-element-interactions',
      ],
      'index-key': ['react-x/no-array-index-key'],
      'hard-coded-color': ['nitpicker/react-no-hardcoded-colors'],
      'inline-style': ['nitpicker/react-single-styling-approach'],
      'missing-dependency': ['react-hooks/exhaustive-deps'],
    });
    expect(exitCode).toBe(1);
  });

  it('applies no React rule to a project that does not depend on react, whatever the exceptions say', () => {
    const { findings } = withoutReact;

    const folder = 'nitpicker/no-unknown-main-folder';
    const naming = 'nitpicker/naming-convention';
    expect(rulesByFile(findings)).toEqual({
      allowed: ['@typescript-eslint/no-misused-promises', naming, 'nitpicker/no-null', folder],
      'class-component': [folder, 'no-restricted-syntax'],
      'conditional-hook': [naming, folder],
      'css-properties.ts': [folder],
      'derived-state': [naming, folder],
      'effect-fetch': [
        naming,
        'nitpicker/no-unhandled-void-promise',
        folder,
        'nitpicker/require-http-timeout',
      ],
      'hard-coded-color': [naming, folder],
      inaccessible: [naming, folder],
      'index-key': [naming, folder],
      'inline-style': [naming, folder],
      'missing-dependency': [naming, folder],
    });
  });

  it('names the configured styling approach', () => {
    const { findings } = cssInJs;

    expect(messageOf(findings, 'nitpicker/react-single-styling-approach')).toBe(
      [
        'Style with styled components (styled-components or Emotion), not an inline `style` object of fixed values:',
        'put them in a styled component, `const Title = styled.h1({ fontSize: 18 })`.',
        'A `style` object stays for values computed at runtime, such as `{ width: progress }`.',
        'An exception fits only for a one-off.',
        'If this is intended, add {"rule":"nitpicker/react-single-styling-approach","paths":["src/main/ui/inline-style.tsx"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
      ].join(' '),
    );
  });
});
