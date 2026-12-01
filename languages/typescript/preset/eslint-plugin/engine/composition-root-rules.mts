import { isCompositionRootFile } from '../rules/boundaries/composition-root-files.mts';
import { optionFacts } from './fact-builders.mts';
import type { EngineRule } from './engine-rule-types.mts';

export const COMPOSITION_ROOT_RULES: readonly (readonly [string, EngineRule])[] = [
  [
    'no-production-console',
    {
      facts: (filename, options) => ({
        'streams-allowed': String(
          Reflect.get(Object(options[0]), 'allowStandardStreams') === true ||
            isCompositionRootFile({ filename, options }),
        ),
      }),
    },
  ],
  [
    'no-branch-in-composition-root',
    {
      facts: (filename, options) => ({
        'composition-root': String(isCompositionRootFile({ filename, options })),
      }),
    },
  ],
  [
    'no-process-access-outside-composition-root',
    {
      facts: (filename, options, project) => ({
        'composition-root': String(isCompositionRootFile({ filename, options })),
        ...optionFacts('allowImportMetaEnv', 'allowBundlerEnv')(filename, options, project),
      }),
    },
  ],
];
