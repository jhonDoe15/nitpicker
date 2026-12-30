import { fieldOf, messageOf } from '../../../../../../shared/values/readers.mts';
import { latestOnly } from '../../../../../../shared/values/caching/latest-only.mts';
import { matchesPathGlob } from '../../../../../../shared/paths/path-glob/path-glob.mts';
import { compositionRootRegExp } from '../boundaries/composition/composition-root-files.mts';

type RootFileOptions = {
  readonly compositionRootPattern?: string;
  readonly entryPoints?: readonly string[];
};

const ENTRY_STEMS = [
  'main',
  'server',
  'composition-root',
  'composition_root',
  'manage',
  'wsgi',
  'asgi',
  'cli',
  'app',
  'application',
  'celery',
  'bootstrap',
  'worker',
];
const ENTRY_FILE = new RegExp(`(?:^|/)(?:${ENTRY_STEMS.join('|')})\\.[cm]?[jt]sx?$`, 'u');
const DOMAIN_DIRECTORY = /(?:^|\/)domain\//u;

function rootPattern(userPattern: string | undefined): RegExp {
  try {
    return compositionRootRegExp(userPattern);
  } catch (error) {
    throw new Error(
      `nitpicker/no-service-locator: the "compositionRootPattern" option ${JSON.stringify(userPattern)} is not a valid regular expression (${messageOf(error)}). Fix the pattern in the rule options.`,
      { cause: error },
    );
  }
}

const PLAIN_NAME = /^[\w@.-]+$/u;
const ANY_NAME = '*';

function lastSegment(file: string): string {
  return file.slice(file.lastIndexOf('/') + 1).toUpperCase();
}

function globMatcher(globs: readonly string[]): (file: string) => boolean {
  const byName = Map.groupBy(globs, (glob) => {
    const name = lastSegment(glob);
    return PLAIN_NAME.test(name) ? name : ANY_NAME;
  });
  return (file) =>
    [lastSegment(file), ANY_NAME].some((name) =>
      byName.get(name)?.some((glob) => matchesPathGlob(file, glob)),
    );
}

function rootFileMatcher(options: RootFileOptions | undefined): (fileName: string) => boolean {
  const isEntryPoint = globMatcher((options?.entryPoints ?? []).map((glob) => `**/${glob}`));
  const pattern = rootPattern(options?.compositionRootPattern);
  return (fileName: string): boolean => {
    const normalized = fileName.replaceAll('\\', '/');
    return (
      pattern.test(normalized) ||
      (ENTRY_FILE.test(normalized) && !DOMAIN_DIRECTORY.test(normalized)) ||
      isEntryPoint(normalized)
    );
  };
}

const matcherOf = latestOnly(
  (options: readonly unknown[]) => {
    const [first] = options;
    const pattern = fieldOf(first, 'compositionRootPattern');
    const entryPoints = fieldOf(first, 'entryPoints');
    return rootFileMatcher({
      ...(typeof pattern === 'string' ? { compositionRootPattern: pattern } : {}),
      ...(Array.isArray(entryPoints)
        ? { entryPoints: entryPoints.filter((entry) => typeof entry === 'string') }
        : {}),
    });
  },
  (left, right) => left === right,
);

export function isRootFile(fileName: string, options: readonly unknown[]): boolean {
  return matcherOf(options)(fileName);
}
