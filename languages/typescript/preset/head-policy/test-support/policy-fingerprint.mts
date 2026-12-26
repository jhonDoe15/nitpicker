import { Linter } from 'eslint';
import parser from '@typescript-eslint/parser';
import { HEAD_POLICY_ENV } from '../../../../../shared/head-policy.mts';
import { strictCruiserConfig } from '../../architecture/cruiser/strict-cruiser-config.mts';
import { featureLayout, layoutFeatures } from '../../architecture/strict-layout.mts';
import { testControlFlowSelectors } from '../../eslint-config/strict/strict-control-flow.mts';
import { escapeHatchSelectors } from '../../eslint-config/strict/strict-escape-hatches.mts';
import { testingLibraryPlugin } from '../../eslint-config/react/react-plugins.mts';
import { nitpickerRules } from '../../eslint-plugin/index.mts';
import { verifyOnEngine } from '../../eslint-plugin/test-support/engine-cases/asked/asked-lint.mts';

const PRODUCTION_FILE = 'src/main/features/orders/cast.ts';
const TEST_FILE = 'src/main/features/orders/orders.test.tsx';

function lintMessages(): string[] {
  const linter = new Linter({ configType: 'flat' });
  const config: Linter.Config[] = [
    {
      files: ['**/*.ts', '**/*.tsx'],
      languageOptions: { parser },
      plugins: { nitpicker: nitpickerRules, 'testing-library': testingLibraryPlugin },
      rules: {
        'nitpicker/no-comments': ['error', { jsdocTypes: true }],
        'testing-library/no-debugging-utils': 'error',
        'nitpicker/no-handwritten-boundary-guard': 'error',
      },
    },
  ];
  const production = verifyOnEngine(linter, {
    code: [
      'const a = /** @type {Order} */ (b);',
      'export function isOrder(value: unknown): value is Order {',
      '  return value !== undefined;',
      '}',
      '',
    ].join('\n'),
    config,
    filename: PRODUCTION_FILE,
  });
  const test = verifyOnEngine(linter, {
    code: "import { screen } from '@testing-library/react';\nscreen.debug();\n",
    config,
    filename: TEST_FILE,
  });
  return [...production, ...test].map(({ ruleId, message }) => `${String(ruleId)}: ${message}`);
}

function fingerprint(): unknown {
  return {
    cruiser: strictCruiserConfig(),
    layoutFeatures: layoutFeatures(),
    featureLayout: featureLayout(),
    escapeHatches: escapeHatchSelectors(),
    testControlFlow: testControlFlowSelectors(),
    lint: lintMessages(),
  };
}

const fingerprints = process.argv.slice(2).map((policyFile) => {
  process.env[HEAD_POLICY_ENV] = policyFile;
  return fingerprint();
});
process.stdout.write(JSON.stringify(fingerprints));
