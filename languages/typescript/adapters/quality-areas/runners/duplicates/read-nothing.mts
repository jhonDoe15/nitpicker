import { globMatcher } from '../../../../../../shared/paths/glob.mts';
import { fieldOf, listOf, textOf } from '../../../../../../shared/values/readers.mts';
import { readProjectFile } from '../../../../../../shared/renamed-clones/files.mts';
import { sourceFilesUnder } from '../../../../preset/duplicates/typed.mts';
import { type JscpdConfig } from '../../typed/repository.mts';

const FORMAT_EXTENSIONS: Readonly<Record<string, readonly string[]>> = {
  typescript: ['.ts', '.mts', '.cts'],
  tsx: ['.tsx'],
  javascript: ['.js', '.mjs', '.cjs'],
  jsx: ['.jsx'],
};
const COMMENTS = /\/\*[\s\S]*?\*\/|\/\/.*$/gmu;
const SHOWN_FILES = 3;
const EVERY_FILE_COUNTS = { minTokens: 1, minLines: 1, noGitignore: true };

function readNoFile(report: unknown): boolean {
  return fieldOf(fieldOf(fieldOf(report, 'statistics'), 'total'), 'sources') === 0;
}

function expectedFiles(projectRoot: string, config: JscpdConfig): string[] {
  const ignored = listOf(config['ignore']).map((glob) => globMatcher(textOf(glob)));
  const formats = new Set(listOf(config['format']).map(textOf));
  const extensions = Object.entries(FORMAT_EXTENSIONS)
    .filter(([format]) => formats.has(format))
    .flatMap(([, names]) => names);
  return sourceFilesUnder(projectRoot, config.path, extensions).filter(
    (file) =>
      !ignored.some((pattern) => pattern.test(file)) &&
      readProjectFile(projectRoot, file)?.replaceAll(COMMENTS, '').trim() !== '',
  );
}

export function requireSourcesRead({
  projectRoot,
  config,
  report,
  scanEveryFile,
}: {
  readonly projectRoot: string;
  readonly config: JscpdConfig;
  readonly report: unknown;
  readonly scanEveryFile: (limits: typeof EVERY_FILE_COUNTS) => unknown;
}): void {
  if (!readNoFile(report)) {
    return;
  }
  const expected = expectedFiles(projectRoot, config);
  if (expected.length > 0 && readNoFile(scanEveryFile(EVERY_FILE_COUNTS))) {
    throw new Error(
      `duplicates: jscpd read none of the ${String(expected.length)} source files under ` +
        `${config.path.join(', ')} (${expected.slice(0, SHOWN_FILES).join(', ')}), so nothing was checked for copies`,
    );
  }
}
