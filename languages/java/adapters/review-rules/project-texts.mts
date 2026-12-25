import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { escapeRegExp as untypedEscapeRegExp } from '../../../../shared/paths/glob.mts';
import { projectFilesUnder as untypedProjectFilesUnder } from '../../../../shared/project-files/project-files.mts';
import { ownFilesOf } from '../../builds/paths/module-path.mts';
import {
  blankComments as untypedBlankComments,
  blankLiterals as untypedBlankLiterals,
  pathInside as untypedPathInside,
  sourceFilesUnder as untypedSourceFilesUnder,
} from './java-sources.mts';

export type TextProject = {
  readonly qualifier: string;
  readonly sourceRoots: readonly string[];
  readonly kotlinSourceRoots: readonly string[];
  readonly resourceRoots: readonly string[];
  readonly testSourceRoots?: readonly string[] | undefined;
  readonly kotlinTestSourceRoots?: readonly string[] | undefined;
};

export type ProjectText = {
  readonly file: string;
  readonly code?: string;
  readonly named: string;
};

const projectFilesUnder: (
  root: string,
  options: {
    readonly includeIgnored: boolean;
    readonly skipDirectory: (directory: unknown, entry: { readonly name: string }) => boolean;
  },
) => string[] = untypedProjectFilesUnder;
const escapeRegExp: (value: string) => string = untypedEscapeRegExp;
const blankComments: (text: string) => string = untypedBlankComments;
const blankLiterals: (text: string) => string = untypedBlankLiterals;
const pathInside: (base: string, relative: string) => string = untypedPathInside;
const sourceFilesUnder: (root: string, extensions: readonly string[]) => string[] =
  untypedSourceFilesUnder;

const CODE_EXTENSIONS = new Set(['.java', '.kt']);
export const BINARY_EXTENSIONS: ReadonlySet<string> = new Set([
  '.class',
  '.jar',
  '.war',
  '.zip',
  '.gz',
  '.tgz',
  '.png',
  '.jpg',
  '.jpeg',
  '.gif',
  '.ico',
  '.pdf',
  '.so',
  '.dll',
  '.exe',
  '.bin',
]);
const DOCUMENT_EXTENSIONS = new Set(['.md', '.markdown', '.adoc', '.rst', '.txt']);
const CONTAINER_FILES = ['Dockerfile', 'Containerfile', '.dockerfile', '.containerfile'];
const XML_COMMENT = /<!--[\s\S]*?-->/gu;
const HASH_COMMENT = /(^|\s)#.*$/gmu;
const LINE_HASH_COMMENT = /^\s*[#!].*$/gmu;
const COMMENT_STYLES = new Map<string, (text: string) => string>([
  ['.xml', (text: string) => text.replaceAll(XML_COMMENT, ' ')],
  ['.gradle', blankComments],
  ['.kts', blankComments],
  ['.yml', (text: string) => text.replaceAll(HASH_COMMENT, '$1')],
  ['.yaml', (text: string) => text.replaceAll(HASH_COMMENT, '$1')],
  ['.toml', (text: string) => text.replaceAll(HASH_COMMENT, '$1')],
  ['.properties', (text: string) => text.replaceAll(LINE_HASH_COMMENT, '')],
]);
const MAX_TEXT_BYTES = 2 * 1024 * 1024;
const WEBAPP_ROOT = 'src/main/webapp';
const CONFIG_ROOT = 'conf';
const ROUTES_FILE = /^routes$|\.routes$/u;
const ROUTE_ACTION = /^\s*[A-Z*]+\s+\S+\s+(?!controllers\.)([\w$.]+\.[\w$]+)/gmu;
const PLAY_CONTROLLERS = 'controllers.';
const DEPENDENCY_DIRECTORY = 'node_modules';

function filesUnder(directory: string): string[] {
  return projectFilesUnder(directory, {
    includeIgnored: true,
    skipDirectory: (_, entry) => entry.name === DEPENDENCY_DIRECTORY,
  });
}

function filesIn(directory: string): string[] {
  if (!existsSync(directory)) {
    return [];
  }
  return readdirSync(directory, { withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => path.join(directory, entry.name));
}

function isText(file: string): boolean {
  const extension = path.extname(file).toLowerCase();
  return (
    !BINARY_EXTENSIONS.has(extension) &&
    !DOCUMENT_EXTENSIONS.has(extension) &&
    statSync(file).size <= MAX_TEXT_BYTES
  );
}

function entryFor(projectRoot: string, file: string): ProjectText | undefined {
  const raw = readFileSync(file, 'utf8');
  const relative = path.relative(projectRoot, file).replaceAll('\\', '/');
  if (CODE_EXTENSIONS.has(path.extname(file))) {
    return { file: relative, code: blankLiterals(raw), named: blankComments(raw) };
  }
  return raw.includes('\0') ? undefined : { file: relative, named: withoutComments(file, raw) };
}

function routeAliases(file: string, text: string): string {
  if (!ROUTES_FILE.test(path.basename(file))) {
    return '';
  }
  return [...text.matchAll(ROUTE_ACTION)]
    .map(([, action = '']) => `\n${PLAY_CONTROLLERS}${action}`)
    .join('');
}

function withoutComments(file: string, raw: string): string {
  const name = path.basename(file);
  const isHashFile =
    CONTAINER_FILES.some((suffix) => name.endsWith(suffix)) || ROUTES_FILE.test(name);
  const strip = isHashFile
    ? (text: string) => text.replaceAll(LINE_HASH_COMMENT, '')
    : COMMENT_STYLES.get(path.extname(file).toLowerCase());
  const text = strip === undefined ? raw : strip(raw);
  return `${text}${routeAliases(file, text)}`;
}

function moduleDirectories(projects: readonly TextProject[]): string[] {
  return [...new Set(['', ...projects.map((project) => project.qualifier)])];
}

export function testRootsOf(
  project: Pick<TextProject, 'testSourceRoots' | 'kotlinTestSourceRoots'>,
): string[] {
  return [...(project.testSourceRoots ?? []), ...(project.kotlinTestSourceRoots ?? [])];
}

function mainFiles(projectRoot: string, project: TextProject): string[] {
  const ownFiles = ownFilesOf(projectRoot, testRootsOf(project));
  return [...project.sourceRoots, ...project.kotlinSourceRoots].flatMap((root) =>
    filesUnder(pathInside(projectRoot, root)).filter(ownFiles(root)),
  );
}

export function readProjectTexts(
  projectRoot: string,
  projects: readonly TextProject[],
): ProjectText[] {
  function inProject(relative: string): string {
    return pathInside(projectRoot, relative);
  }
  const resourceRoots = projects.flatMap((project) => project.resourceRoots);
  const directories = moduleDirectories(projects);
  const files = [
    ...projects.flatMap((project) => mainFiles(projectRoot, project)),
    ...resourceRoots.flatMap((root) => filesUnder(inProject(root))),
    ...directories.flatMap((directory) => filesUnder(inProject(path.join(directory, WEBAPP_ROOT)))),
    ...directories.flatMap((directory) => filesUnder(inProject(path.join(directory, CONFIG_ROOT)))),
    ...directories.flatMap((directory) => filesIn(inProject(directory || '.'))),
    ...sourceFilesUnder(path.resolve(projectRoot), CONTAINER_FILES),
  ];
  return [...new Set(files)]
    .filter(isText)
    .map((file) => entryFor(projectRoot, file))
    .filter((entry) => entry !== undefined);
}

export function isNamedElsewhere(
  texts: readonly ProjectText[],
  { file, className }: { readonly file: string; readonly className: string },
): boolean {
  const dot = className.lastIndexOf('.');
  const simpleName = className.slice(dot + 1);
  const packageName = className.slice(0, Math.max(0, dot));
  const qualified = new RegExp(String.raw`(?<![\w$.])${escapeRegExp(className)}(?!\w)`, 'u');
  const simple = new RegExp(String.raw`(?<![\w$])${escapeRegExp(simpleName)}(?![\w$])`, 'u');
  const sees = new RegExp(
    String.raw`^\s*(?:package\s+${escapeRegExp(packageName)}\s*;?\s*$|import\s+${escapeRegExp(packageName)}\.\*)`,
    'mu',
  );
  return texts.some(
    (entry) =>
      entry.file !== file &&
      (qualified.test(entry.named) ||
        (entry.code !== undefined &&
          path.basename(entry.file).split('.')[0] !== simpleName &&
          simple.test(entry.code) &&
          sees.test(entry.code))),
  );
}
