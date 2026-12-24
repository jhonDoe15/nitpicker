import { isCompositionRootFile } from '../rules/boundaries/composition/composition-root-files.mts';
import { allowsTestWrites } from '../rules/modules/entry/test-environment-writes.mts';
import { isRootFile } from '../rules/service-locator/root-files.mts';
import { optionFacts } from './fact-builders.mts';
import type { EngineRule } from './typed/rule-facts.mts';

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
        'test-setup': String(allowsTestWrites(filename, project.root)),
        ...optionFacts('allowImportMetaEnv', 'allowBundlerEnv')(filename, options, project),
      }),
    },
  ],
  [
    'no-managed-resource-construction-outside-composition-roots',
    {
      facts: (filename, options) => ({
        'composition-root': String(isCompositionRootFile({ filename, options })),
      }),
    },
  ],
  [
    'no-service-locator',
    {
      needs: 'types',
      facts: (filename, options) => ({
        'root-file': String(isRootFile(filename, options)),
      }),
    },
  ],
];
