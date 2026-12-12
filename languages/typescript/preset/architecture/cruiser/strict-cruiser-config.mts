import { EXCLUDED_PATH_PATTERN, codeExtensionNames } from '../../layout.mts';
import { rootPattern } from '../../layout/source-root/root-paths.mts';
import { readLayout } from '../../head-policy.mts';
import { gatedElsewherePattern } from '../outside-roots/gated-elsewhere.mts';
import { outsideRootsRule } from '../outside-roots/outside-roots.mts';
import { strictBoundaryRules } from '../strict-boundary-rules.mts';
import { testFilePaths } from '../strict-layout.mts';

const STORY_FILE = '\\.(?:stories|story)\\.[^/]+$';
const COMPILED_AWAY = ['type-only', 'pre-compilation-only'];

function cruiserConfigFor({
  sourceRoots,
  testRoots,
  excludePattern,
  generatedFilePattern,
  excludedGlobs,
}: ReturnType<typeof readLayout>) {
  const testFiles = testFilePaths();
  const productionSource = {
    path: `(?:^|/)${rootPattern(sourceRoots)}`,
    pathNot: [...testFiles, STORY_FILE],
  };
  return {
    forbidden: [
      {
        name: 'no-production-to-test',
        severity: 'error',
        from: productionSource,
        to: { path: testFiles },
      },
      {
        name: 'no-production-cycles',
        severity: 'error',
        from: productionSource,
        to: {
          circular: true,
          dependencyTypesNot: COMPILED_AWAY,
          viaOnly: { dependencyTypesNot: COMPILED_AWAY },
        },
      },
      outsideRootsRule({
        productionSource,
        roots: [...sourceRoots, ...testRoots],
        excludePattern,
        generatedFilePattern,
        gatedElsewhere: gatedElsewherePattern(process.cwd(), excludedGlobs),
      }),
      ...strictBoundaryRules(),
    ],
    required: [],
    options: cruiserOptions(excludePattern),
  };
}

function cruiserOptions(excludePattern: string | undefined) {
  return {
    preserveSymlinks: true,
    doNotFollow: {
      path: [EXCLUDED_PATH_PATTERN, excludePattern]
        .filter((pattern) => pattern !== undefined)
        .join('|'),
    },
    tsConfig: {
      fileName: 'tsconfig.quality.json',
    },
    tsPreCompilationDeps: 'specify',
    enhancedResolveOptions: {
      extensions: [...codeExtensionNames.map((extension) => `.${extension}`), '.json'],
    },
  };
}

export type StrictCruiserConfig = ReturnType<typeof cruiserConfigFor>;

export function strictCruiserConfig(): StrictCruiserConfig {
  return cruiserConfigFor(readLayout());
}
