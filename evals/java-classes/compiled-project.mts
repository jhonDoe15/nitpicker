import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { TOOL_TIMEOUT_MS } from '../../shared/processes/deadlines.mts';

export type CompiledProject = {
  readonly reportRoot: string;
  readonly classes: string;
  readonly testClasses: string;
  readonly qualifier: string;
  readonly sourceRoots: readonly string[];
  readonly testSourceRoots: readonly string[];
  readonly resourceRoots: readonly string[];
};
type Located = {
  readonly path: string;
  readonly rule: string;
  readonly message?: string | undefined;
  readonly location: { readonly line: number };
};
type Compiled = { readonly folder: string; readonly edges: string };
type Inputs = {
  readonly list: string;
  readonly classpath: string;
  readonly directory: string;
};

const JDEPS_LIMIT_BYTES = 1 << 28;
const EXPORTS = ['--add-exports', 'java.base/sun.nio.ch=ALL-UNNAMED'];
const LOMBOK_IMPORT = /^import lombok\./mu;
const LOMBOK = ['-processor', 'lombok.launch.AnnotationProcessorHider$AnnotationProcessor'];
const CLASS_FILE = /^(\S+)\.class$/gmu;
const CLASS_LINE = /^ +(\S+) +->/gmu;

export function javaFilesIn(list: string): string[] {
  return readFileSync(list, 'utf8')
    .split(/\r\n|\r|\n/u)
    .filter((file) => file.endsWith('.java'));
}

export function writeReport(out: string, found: readonly Located[]): void {
  const findings = found.map((finding) => ({
    file: finding.path,
    rule: finding.rule,
    line: finding.location.line,
    column: 1,
    message: finding.message ?? '',
  }));
  writeFileSync(out, JSON.stringify({ findings }));
}

function rootsOf(root: string, files: readonly string[], set: string): string[] {
  const marker = `src/${set}/java/`;
  return [
    ...new Set(
      files
        .filter((file) => file.includes(marker))
        .map((file) => path.relative(root, file.slice(0, file.indexOf(marker) + marker.length))),
    ),
  ];
}

function classFilesIn(jar: string): string[] {
  const listed = execFileSync('jar', ['tf', jar], {
    encoding: 'utf8',
    maxBuffer: JDEPS_LIMIT_BYTES,
    timeout: TOOL_TIMEOUT_MS,
  });
  return [...listed.matchAll(CLASS_FILE)].map((match) => match[1] ?? '');
}

function edgesOf(classes: string): string {
  return execFileSync('jdeps', ['-verbose:class', '-filter:none', classes], {
    encoding: 'utf8',
    maxBuffer: JDEPS_LIMIT_BYTES,
    timeout: TOOL_TIMEOUT_MS,
  });
}

function writeEdges(reportRoot: string, main: string, test: string): void {
  const names = [...main.matchAll(CLASS_LINE)].map((match) => match[1] ?? '');
  mkdirSync(reportRoot, { recursive: true });
  writeFileSync(path.join(reportRoot, 'jdeps.txt'), main);
  writeFileSync(path.join(reportRoot, 'jdeps-test.txt'), test);
  writeFileSync(path.join(reportRoot, 'jdeps-classes.txt'), [...new Set(names)].join('\n'));
}

function processing(sources: readonly string[]): string[] {
  return sources.some((source) => LOMBOK_IMPORT.test(readFileSync(source, 'utf8')))
    ? LOMBOK
    : ['-proc:none'];
}

function compiled(folder: string, sources: readonly string[], onPath: string): Compiled {
  mkdirSync(folder, { recursive: true });
  if (sources.length === 0) {
    return { folder, edges: '' };
  }
  const target = ['-parameters', '-nowarn', '-cp', onPath, '-d', folder];
  const options = [...EXPORTS, ...processing(sources), ...target];
  execFileSync('javac', [...options, ...sources], {
    stdio: ['ignore', 'ignore', 'inherit'],
    timeout: TOOL_TIMEOUT_MS,
  });
  return { folder, edges: edgesOf(folder) };
}

export function withScratch<Result>(use: (work: string) => Result): Result {
  const work = mkdtempSync(path.join(tmpdir(), 'nitpicker-rule-proof-'));
  try {
    return use(work);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

export function compiledProject(
  work: string,
  { list, classpath, directory }: Inputs,
): CompiledProject {
  const root = path.resolve(directory);
  const files = javaFilesIn(list);
  const reportRoot = path.join(work, 'report');
  function sourcesIn(set: string): string[] {
    return files.filter((file) => file.includes(`src/${set}/java/`));
  }
  const main = compiled(path.join(work, 'main'), sourcesIn('main'), classpath);
  const test = compiled(
    path.join(work, 'test'),
    sourcesIn('test'),
    [main.folder, classpath].join(path.delimiter),
  );
  writeEdges(reportRoot, main.edges, test.edges);
  return {
    reportRoot,
    classes: main.folder,
    testClasses: test.folder,
    qualifier: '',
    sourceRoots: rootsOf(root, files, 'main'),
    testSourceRoots: rootsOf(root, files, 'test'),
    resourceRoots: ['src/main/resources'],
  };
}

function unpacked(jar: string, folder: string): string {
  mkdirSync(folder, { recursive: true });
  execFileSync('jar', ['xf', path.resolve(jar)], {
    cwd: folder,
    stdio: ['ignore', 'ignore', 'inherit'],
    timeout: TOOL_TIMEOUT_MS,
  });
  return folder;
}

export function releasedModules(
  work: string,
  { list, classpath, directory }: Inputs,
): CompiledProject[] {
  const root = path.resolve(directory);
  const files = new Set(javaFilesIn(list).map((file) => path.relative(root, file)));
  const roots = rootsOf(root, javaFilesIn(list), 'main');
  return classpath.split(path.delimiter).flatMap((jar, index) => {
    const names = classFilesIn(jar);
    const sourceRoot = roots.find((folder) =>
      names.some((name) => files.has(path.join(folder, `${name}.java`))),
    );
    if (sourceRoot === undefined) {
      return [];
    }
    const qualifier = sourceRoot.replace(/\/?src\/main\/java\/?$/u, '');
    const reportRoot = path.join(work, String(index));
    writeEdges(reportRoot, edgesOf(jar), '');
    return [
      {
        reportRoot,
        classes: unpacked(jar, path.join(reportRoot, 'classes')),
        testClasses: '',
        qualifier,
        sourceRoots: [sourceRoot],
        testSourceRoots: [],
        resourceRoots: [path.join(qualifier, 'src/main/resources')],
      },
    ];
  });
}

export function holdsSeveralModules(list: string): boolean {
  const roots = javaFilesIn(list).map((file) => file.split('/src/main/java/'));
  return new Set(roots.filter((parts) => parts.length > 1).map(([folder]) => folder)).size > 1;
}
