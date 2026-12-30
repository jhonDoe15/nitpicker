import { existsSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { pathInside } from '../../../shared/filesystem.mts';
import { globMatcher } from '../../../shared/paths/glob.mts';
import { DUPLICATES_MODE } from '../../../shared/policy.mts';
import { RENAMED_SETTINGS, withNormalizedTree } from '../../../shared/renamed-clones/tree.mts';
import { listOf, textOf } from '../../../shared/values/readers.mts';
import { headJscpdSettings, layeredJscpdConfig, renamedJscpdSettings } from './config.mts';
import type { JscpdSettings } from './config.mts';
import { trackTemporaryPath, untrackTemporaryPath } from '../temporary-files.mts';
import { rootsPattern } from './skipped-folders.mts';
import { type CopyScan, tokenCopies } from './token-copies/token-copies.mts';

type Environment = Readonly<Record<string, string | undefined>>;
type RenamedInput = { readonly syntax: string; readonly files: readonly string[] };
type Scanned = {
  readonly cwd: string;
  readonly roots: readonly string[];
  readonly format: string;
  readonly together: boolean;
  readonly ignore: readonly string[];
  readonly settings: JscpdSettings;
};
type Request = Omit<Scanned, 'settings'> & {
  readonly environment: Environment;
  readonly reportRoot: string;
  readonly reportFile?: string;
  readonly renamed: RenamedInput | undefined;
};

export const DUPLICATES_TOOL = 'duplicates';
export const DUPLICATES_REPORT = 'duplicates.json';
const JSCPD_SETTINGS = { minTokens: 50, minLines: 5, threshold: 100, mode: DUPLICATES_MODE };
const PATTERN_WILDCARD = /[*?]/u;

export function insideReportRoot(reportRoot: string, ...segments: string[]): string {
  const root = path.resolve(reportRoot);
  const target = path.resolve(root, ...segments);
  if (!target.startsWith(`${root}${path.sep}`)) {
    throw new Error(`Report path escapes ${root}: ${target}`);
  }
  return target;
}

export function renamedReportFile(reportFile: string): string {
  return `renamed-${reportFile}`;
}

function countedPatterns(settings: JscpdSettings): string[] {
  return listOf(settings['ignorePattern'])
    .map(textOf)
    .filter((pattern) => PATTERN_WILDCARD.test(pattern) || path.isAbsolute(pattern));
}

function scansOf({ cwd, roots, format, together, ignore, settings }: Scanned): CopyScan[] {
  const shared = {
    ...settings,
    project: path.resolve(cwd),
    format: [format],
    ignore,
    ignorePattern: countedPatterns(settings),
  };
  if (together) {
    return roots.length === 0 ? [] : [{ ...shared, path: ['.'], pattern: rootsPattern(roots) }];
  }
  return roots.map((root) => ({ ...shared, path: [root] }));
}

function writeRuns(file: string, scans: readonly CopyScan[], reports: readonly unknown[]): void {
  const runs = scans
    .slice(0, reports.length)
    .map(({ path: [root] }, index) => ({ root, report: reports[index] }));
  writeFileSync(file, `${JSON.stringify({ runs })}\n`);
}

function withRenamedScans(
  scanned: Scanned,
  renamed: RenamedInput,
  run: (scans: readonly CopyScan[]) => void,
): void {
  const { cwd, roots, ignore, settings } = scanned;
  const ignored = ignore.map((glob) => globMatcher(glob));
  const files = renamed.files.filter((file) => !ignored.some((pattern) => pattern.test(file)));
  withNormalizedTree(
    {
      projectRoot: cwd,
      files,
      syntaxOf: () => renamed.syntax,
      temporaryPaths: { track: trackTemporaryPath, untrack: untrackTemporaryPath },
    },
    ({ tree }) => {
      const inTree = roots.filter((folder) => {
        const absolute = pathInside(tree, folder);
        return absolute !== undefined && existsSync(absolute);
      });
      run(
        scansOf({
          ...scanned,
          cwd: tree,
          roots: inTree,
          settings: renamedJscpdSettings(settings, RENAMED_SETTINGS),
        }),
      );
    },
  );
}

export function runJscpd({
  environment,
  reportRoot,
  reportFile = DUPLICATES_REPORT,
  renamed,
  ...scanned
}: Request): void {
  const { ignore: projectIgnore = [], ...settings } = layeredJscpdConfig(
    JSCPD_SETTINGS,
    headJscpdSettings(environment),
  );
  const shared = {
    ...scanned,
    ignore: [...new Set([...scanned.ignore, ...projectIgnore])],
    settings,
  };
  const plain = scansOf(shared);
  const file = insideReportRoot(reportRoot, reportFile);
  if (renamed === undefined) {
    writeRuns(file, plain, tokenCopies(plain, environment) ?? []);
    return;
  }
  withRenamedScans(shared, renamed, (scans) => {
    const reports = tokenCopies([...plain, ...scans], environment) ?? [];
    writeRuns(file, plain, reports.slice(0, plain.length));
    const renamedFile = insideReportRoot(reportRoot, renamedReportFile(reportFile));
    writeRuns(renamedFile, scans, reports.slice(plain.length));
  });
}
