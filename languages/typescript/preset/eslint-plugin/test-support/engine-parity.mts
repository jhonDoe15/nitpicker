import { rmSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import { normalizeEslintResults } from '../../../adapters/eslint/normalize.mts';
import { lintWithOxlint } from '../../../adapters/oxlint/oxlint-runner.mts';
import { createProject } from '../../../adapters/oxlint/test-support/oxlint-project.mts';

type PolicyPart = 'logic' | 'production-policy' | 'layout';

type Findings = ReturnType<typeof normalizeEslintResults>;

type ParityCase = { javascript: boolean; files: Record<string, string>; expected: string[] };

type ParityOptions = {
  title: string;
  itTitle: string;
  rule: string;
  prefix: string;
  policy: PolicyPart;
  environment: NodeJS.ProcessEnv;
  cases: ParityCase[];
};

const TSCONFIG = JSON.stringify({
  compilerOptions: { noEmit: true, types: [], lib: ['ES2023'], strict: true, allowJs: true },
  include: ['src', 'test'],
});

const PATTERNS = ['src/**/*.{ts,mjs}', 'test/**/*.{ts,mjs}'];

function policySource(part: PolicyPart, javascript: boolean): string {
  const helper = checkoutModuleUrl(new URL('../../test-support/policy-part.mjs', import.meta.url));
  const policy = { preset: javascript ? 'javascript' : 'typescript' };
  return `import { policyPart } from ${JSON.stringify(helper.href)};

const parserOptions = { project: './tsconfig.json', tsconfigRootDir: import.meta.dirname };
const project = { policy: ${JSON.stringify(policy)}, parserOptions };
const testFiles = { files: ['test/**'], rules: {} };
export default [...(await policyPart(['${part}'], project)), testFiles];
`;
}

function findingsOf(root: string, results: unknown): Findings {
  return normalizeEslintResults({ value: results, projectRoot: root, analyzerName: 'eslint-lint' });
}

async function oxlintFindings(root: string, environment: NodeJS.ProcessEnv): Promise<Findings> {
  const results: unknown = await Reflect.apply(lintWithOxlint, undefined, [
    {
      options: { projectRoot: root, patterns: PATTERNS },
      environment: {
        ...environment,
        NITPICKER_DIFF_ESLINT_POLICY_CONFIG: path.join(root, 'policy.mjs'),
        NITPICKER_DIFF_ESLINT_PROJECT_ROOT: root,
      },
      runEslintCli: () => [],
    },
  ]);
  return findingsOf(root, results);
}

function located(findings: Findings, rule: string): string[] {
  return findings
    .filter((finding) => finding.rule === rule)
    .map(({ path: file, location }) => `${file}:${String(location?.line)}`)
    .sort((left, right) => left.localeCompare(right));
}

export function describeEngineParity(options: ParityOptions): void {
  describe.each(options.cases)(`${options.title} (javascript: $javascript)`, (parityCase) => {
    const root = createProject(options.prefix, {
      'policy.mjs': policySource(options.policy, parityCase.javascript),
      'tsconfig.json': TSCONFIG,
      ...parityCase.files,
    });
    afterAll(() => {
      rmSync(root, { recursive: true, force: true });
    });

    it(options.itTitle, async () => {
      const found = await oxlintFindings(root, options.environment);
      expect(located(found, options.rule)).toEqual(parityCase.expected);
    });
  });
}

export function bannedAndAllowedCase(options: {
  javascript: boolean;
  extension: string;
  banned: string;
  allowed: string;
  expectedFor: (bannedFiles: string[]) => string[];
}): ParityCase {
  const { extension, banned, allowed } = options;
  const bannedFiles = [`src/main/banned.${extension}`, `test/banned.test.${extension}`];
  return {
    javascript: options.javascript,
    files: {
      ...Object.fromEntries(bannedFiles.map((file) => [file, banned])),
      [`src/main/allowed.${extension}`]: allowed,
      [`test/allowed.test.${extension}`]: allowed,
    },
    expected: options.expectedFor(bannedFiles),
  };
}
