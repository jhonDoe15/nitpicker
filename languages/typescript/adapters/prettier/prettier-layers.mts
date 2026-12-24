import path from 'node:path';
import type * as Prettier from 'prettier';
import { fieldsOf, textsOf } from '../../../../shared/values/readers.mts';
import {
  followedPrettierOptions as untypedFollowedPrettierOptions,
  prettierConventionOptions as untypedPrettierConventionOptions,
} from '../../conventions/prettier-conventions.mts';
import {
  dataConventionOptions,
  dataFileKind,
} from '../../conventions/measures/data-conventions.mts';
import { readHeadPolicy } from '../../preset/head-policy.mts';
import { SCRIPT_FILE } from '../../../../shared/patterns/file-patterns.mts';

type Conventions = Readonly<Record<string, unknown>>;
type LayerSettings = {
  readonly precedence: unknown;
  readonly policyOptions: object;
  readonly liveProjectRoot: string;
  readonly relativePath: string;
  readonly onConfigError?: (error: unknown) => void;
};
type IgnoreSettings = {
  readonly precedence: unknown;
  readonly policyIgnorePath: string | undefined;
  readonly projectRoot: string;
  readonly liveProjectRoot: string;
  readonly relativePath: string;
  readonly onConfigError?: (error: unknown) => void;
};

const followedPrettierOptions: (conventions: Conventions) => Prettier.Options =
  untypedFollowedPrettierOptions;
const prettierConventionOptions: (conventions: Conventions) => Prettier.Options =
  untypedPrettierConventionOptions;

export async function layeredPrettierOptions(
  prettier: Pick<typeof Prettier, 'resolveConfig'>,
  settings: LayerSettings,
): Promise<Prettier.Options> {
  const layers = await Promise.all(
    withDetectedBase(settings.precedence).map((layer) => layerOptions(prettier, settings, layer)),
  );
  return Object.fromEntries(layers.toReversed().flatMap((layer) => Object.entries(layer)));
}

function withDetectedBase(value: unknown): string[] {
  const precedence = textsOf(value);
  return precedence.includes('nitpicker') ? precedence : [...precedence, 'detected'];
}

async function layerOptions(
  prettier: Pick<typeof Prettier, 'resolveConfig'>,
  settings: LayerSettings,
  layer: string,
): Promise<Prettier.Options> {
  const { policyOptions, liveProjectRoot, relativePath, onConfigError } = settings;
  if (layer === 'nitpicker') {
    return { ...policyOptions, ...conventionOptions(relativePath, { followed: false }) };
  }
  if (layer === 'detected') {
    return conventionOptions(relativePath, { followed: true });
  }
  try {
    return (
      (await prettier.resolveConfig(path.join(liveProjectRoot, relativePath), {
        editorconfig: true,
      })) ?? {}
    );
  } catch (error) {
    if (onConfigError === undefined) {
      throw error;
    }
    onConfigError(error);
    return {};
  }
}

function conventionOptions(
  relativePath: string,
  { followed }: { readonly followed: boolean },
): Prettier.Options {
  const conventions = fieldsOf(readHeadPolicy().conventions);
  if (SCRIPT_FILE.test(relativePath)) {
    return followed ? followedPrettierOptions(conventions) : prettierConventionOptions(conventions);
  }
  const kind = dataFileKind(relativePath);
  return kind === undefined ? {} : dataConventionOptions(kind, conventions, { followed });
}

export async function isIgnoredByLayers(
  prettier: typeof Prettier,
  settings: IgnoreSettings,
): Promise<boolean> {
  const { precedence, policyIgnorePath, projectRoot, liveProjectRoot, relativePath } = settings;
  const reader = { prettier, onConfigError: settings.onConfigError };
  const policyInfo = await fileInfoOf(reader, path.join(projectRoot, relativePath), {
    ...(policyIgnorePath === undefined ? {} : { ignorePath: policyIgnorePath }),
  });
  if (policyInfo.ignored || policyInfo.inferredParser === null) {
    return true;
  }
  if (!textsOf(precedence).includes('project')) {
    return false;
  }
  const projectInfo = await fileInfoOf(reader, path.join(liveProjectRoot, relativePath), {
    ignorePath: path.join(liveProjectRoot, '.prettierignore'),
  });
  return projectInfo.ignored;
}

async function fileInfoOf(
  {
    prettier,
    onConfigError,
  }: {
    readonly prettier: Pick<typeof Prettier, 'getFileInfo'>;
    readonly onConfigError: LayerSettings['onConfigError'];
  },
  filePath: string,
  options: Prettier.FileInfoOptions,
): Promise<Prettier.FileInfoResult> {
  try {
    return await prettier.getFileInfo(filePath, options);
  } catch (error) {
    if (onConfigError === undefined) {
      throw error;
    }
    onConfigError(error);
    return prettier.getFileInfo(filePath, { ...options, resolveConfig: false });
  }
}
