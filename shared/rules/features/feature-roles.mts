import { globMatcher } from '../../paths/glob.mts';
import { memoized } from '../../values/caching/memoized.mts';
import { fieldOf, objectOf, textOf } from '../../values/readers.mts';
import type {
  FeatureLayout,
  FeatureLayoutInput,
  FeatureRole,
  FeatureSide,
  PublicFace,
  PublicFeatureRole,
  RoleLayout,
  RoleLike,
} from './typed/role-types.mts';

const DEFAULT_FEATURE_LAYOUT = { sharedRoots: ['**/shared'], featureRoots: ['**/features'] };

const RUST_FOLDER_MODULE = /(?:^|\/)(?:mod|lib|main)\.rs$/u;
const RUST_SOURCE_ROOT = /^src\//u;

function rustModulePath(inside: string): string[] {
  const module = inside
    .replace(RUST_SOURCE_ROOT, '')
    .replace(RUST_FOLDER_MODULE, '')
    .replace(/\.rs$/u, '');
  return module === '' ? [] : module.split('/');
}

const INIT_MODULE = /^__init__\.pyi?$/u;
const INDEX_MODULE = /^index\.[cm]?[jt]sx?$/u;

export const PUBLIC_FACES: Readonly<
  Record<'python' | 'jvm' | 'go' | 'typescript' | 'rust', PublicFace>
> = {
  python: {
    isPublic: (name) => INIT_MODULE.test(name) || !name.startsWith('_'),
    describe: (directory) =>
      `${directory}/__init__.py (re-export names or sub-packages there) or a module directly in ${directory}/ not starting with "_"`,
  },
  jvm: {
    isPublic: () => true,
    describe: (directory) => `a class directly in ${directory}/`,
  },
  go: {
    isPublic: () => true,
    describe: (directory) => `the package directly in ${directory}/`,
  },
  typescript: {
    isPublic: (name) => INDEX_MODULE.test(name),
    describe: (directory) => `${directory}/index.ts`,
  },
  rust: {
    place: (file) => (RUST_FOLDER_MODULE.test(file) ? file : file.replace(/\.rs$/u, '/mod.rs')),
    nested: true,
    isPublic: (inside) => rustModulePath(inside).length <= 1,
    describe: (directory) => `the root module of ${directory} or a module directly under it`,
  },
};

export function isFeatureSide(role: RoleLike): role is FeatureSide {
  return (
    role.kind === 'feature' && typeof role.directory === 'string' && typeof role.name === 'string'
  );
}

export function featureLayout(layout: FeatureLayoutInput = {}): FeatureLayout {
  return {
    sharedRoots: layout.sharedRoots ?? DEFAULT_FEATURE_LAYOUT.sharedRoots,
    featureRoots: layout.featureRoots ?? DEFAULT_FEATURE_LAYOUT.featureRoots,
    sharedInsideFeatures: Boolean(layout.sharedInsideFeatures ?? layout.sharedRoots !== undefined),
    notFeatures: layout.notFeatures ?? [],
    notFeatureFolders: layout.notFeatureFolders ?? [],
    aliases: layout.aliases ?? {},
  };
}

type Prefix = { readonly folder: string; readonly child: string; readonly isLast: boolean };

function folderPrefixes(file: string): Prefix[] {
  const parts = file.split('/');
  return parts.slice(1).map((child, index) => ({
    folder: parts.slice(0, index + 1).join('/'),
    child,
    isLast: index + 2 === parts.length,
  }));
}

function folderMatcher(globs: readonly string[]): (folder: string) => boolean {
  const patterns = globs.map((glob) => globMatcher(glob));
  return memoized((folder: string) => patterns.some((pattern) => pattern.test(folder)));
}

function joinedFolder(folder: string, child: string): string {
  return [folder, child].join('/');
}

function isShared(
  sharedFolder: string | undefined,
  featureDirectory: string | undefined,
  sharedInsideFeatures: boolean,
): boolean {
  return (
    sharedFolder !== undefined &&
    (sharedInsideFeatures ||
      featureDirectory === undefined ||
      sharedFolder.length <= featureDirectory.length)
  );
}

export function featureRoles({
  sharedRoots,
  featureRoots,
  sharedInsideFeatures = false,
  notFeatures = [],
  notFeatureFolders = [],
  aliases = {},
}: RoleLayout): (file: string) => FeatureRole {
  const isSharedRoot = folderMatcher(sharedRoots);
  const isFeatureRoot = folderMatcher(featureRoots);
  const excluded = new Set(notFeatures);
  const excludedFolders = new Set(notFeatureFolders);
  return (file) => {
    const prefixes = folderPrefixes(file);
    const sharedFolder = prefixes.find(({ folder }) => isSharedRoot(folder))?.folder;
    const feature = prefixes.findLast(
      ({ folder, child, isLast }) =>
        !isLast &&
        !excluded.has(child) &&
        !excludedFolders.has(joinedFolder(folder, child)) &&
        isFeatureRoot(folder),
    );
    const folder = feature === undefined ? undefined : joinedFolder(feature.folder, feature.child);
    if (isShared(sharedFolder, folder, sharedInsideFeatures)) {
      return { kind: 'shared' };
    }
    if (feature === undefined || folder === undefined) {
      return { kind: 'other' };
    }
    const role: FeatureSide = { kind: 'feature', directory: folder, name: feature.child };
    const alias = Object.hasOwn(aliases, folder) ? aliases[folder] : undefined;
    return alias === undefined ? role : { ...role, directory: alias, folder };
  };
}

function isPublicFace(face: unknown): face is PublicFace {
  return (
    typeof fieldOf(face, 'isPublic') === 'function' &&
    typeof fieldOf(face, 'describe') === 'function'
  );
}

export function featureRoleContract(
  layout: unknown,
  publicFace: unknown,
): (file: string) => FeatureRole | PublicFeatureRole {
  if (!isPublicFace(publicFace)) {
    throw new TypeError(
      '"publicFace" must be { isPublic, describe }, such as PUBLIC_FACES.python (shared/rules/features/feature-roles.mjs): the feature boundary rules need to know which files a feature exposes',
    );
  }
  return withPublicFace(featureRoles(featureLayout(objectOf(layout))), publicFace);
}

export function withPublicFace<Role extends RoleLike>(
  roleOf: (file: string) => Role,
  publicFace: PublicFace,
): (file: string) => Role | (Role & { readonly isPublic: boolean; readonly face: string }) {
  return (file) => {
    const placed = publicFace.place?.(file) ?? file;
    const role = roleOf(placed);
    if (role.kind !== 'feature') {
      return role;
    }
    const directory = textOf(role.directory);
    const inside = placed.slice((role.folder ?? directory).length + 1);
    return {
      ...role,
      isPublic:
        (publicFace.nested === true || !inside.includes('/')) && publicFace.isPublic(inside),
      face: publicFace.describe(directory),
    };
  };
}
