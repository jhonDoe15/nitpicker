import { cpSync, existsSync, readFileSync, readdirSync, rmSync, statSync } from 'node:fs';
import path from 'node:path';
import { isStrictlyInside } from '../../../../../shared/filesystem.mts';
import type { MavenModule } from '../../typed/maven-values.mts';

const JAVA = '.java';
const CLASS = '.class';
const CLASSLESS = new Set(['package-info.java', 'module-info.java']);
const GENERATED = ['generated-sources', 'generated-test-sources'];
const METADATA = 'META-INF';

type Module = Pick<
  MavenModule,
  | 'basedir'
  | 'buildDirectory'
  | 'coordinates'
  | 'requires'
  | 'packaging'
  | 'pomFile'
  | 'kotlin'
  | 'sourceRoots'
  | 'testSourceRoots'
  | 'outputDirectory'
  | 'testOutputDirectory'
>;
export type BuiltRequest = {
  readonly checkout: string;
  readonly live: string;
  readonly reactor: readonly Module[];
};
export type BuiltOutputs = { readonly discard: () => void };

type Copy = { readonly from: string; readonly to: string };
type CompileSet = {
  readonly phase: string;
  readonly roots: readonly string[];
  readonly output: string;
};
type Compiled = { readonly copies: Copy[]; readonly since: number; readonly newest: number };
type Sets = { readonly module: Module; readonly main: Compiled; readonly test: Compiled };

class Stale extends Error {}

function require_(holds: boolean): void {
  if (!holds) {
    throw new Stale();
  }
}

function liveOf({ checkout, live }: BuiltRequest, file: string): string {
  require_(file === checkout || isStrictlyInside(checkout, file));
  return path.join(live, path.relative(checkout, file));
}

function listed(file: string): string[] {
  require_(existsSync(file));
  return readFileSync(file, 'utf8')
    .split(/\r?\n/u)
    .filter((line) => line !== '');
}

function javaSources(root: string): string[] {
  return existsSync(root)
    ? readdirSync(root, { recursive: true, encoding: 'utf8' })
        .filter((name) => name.endsWith(JAVA))
        .map((name) => path.join(root, name))
    : [];
}

function sameBytes(left: string, right: string): boolean {
  return existsSync(left) && readFileSync(left).equals(readFileSync(right));
}

function requireUnchanged(request: BuiltRequest, file: string, since: number): void {
  const live = liveOf(request, file);
  require_(sameBytes(live, file) && statSync(live).mtimeMs <= since);
}

function classOf(source: string, roots: readonly string[]): string {
  const root = roots.find((candidate) => isStrictlyInside(candidate, source));
  require_(root !== undefined);
  return `${path.relative(root ?? '', source).slice(0, -JAVA.length)}${CLASS}`
    .split(path.sep)
    .join('/');
}

function compiled(request: BuiltRequest, module: Module, set: CompileSet): Compiled {
  const own = set.roots.filter((root) => !isStrictlyInside(module.buildDirectory, root));
  const sources = own.flatMap(javaSources);
  const status = liveOf(
    request,
    path.join(module.buildDirectory, 'maven-status/maven-compiler-plugin', set.phase),
  );
  const built = liveOf(request, module.buildDirectory);
  const inputs = path.join(status, 'inputFiles.lst');
  if (sources.length === 0) {
    require_(!existsSync(inputs) || listed(inputs).every((file) => isStrictlyInside(built, file)));
    return { copies: [], since: Number.POSITIVE_INFINITY, newest: 0 };
  }
  const created = path.join(status, 'createdFiles.lst');
  const classes = listed(created);
  const since = statSync(inputs, { throwIfNoEntry: false })?.mtimeMs ?? 0;
  const builtAt = statSync(created).mtimeMs;
  const recorded = listed(inputs).filter((file) => !isStrictlyInside(built, file));
  require_(recorded.length === sources.length);
  const known = new Set(recorded);
  const produced = new Set(classes);
  for (const source of sources) {
    requireUnchanged(request, source, since);
    require_(known.has(liveOf(request, source)));
    require_(CLASSLESS.has(path.basename(source)) || produced.has(classOf(source, own)));
  }
  const output = liveOf(request, set.output);
  for (const name of classes) {
    const written = statSync(path.join(output, name), { throwIfNoEntry: false });
    require_(written !== undefined && written.mtimeMs <= builtAt);
  }
  const metadata = existsSync(path.join(output, METADATA)) ? [METADATA] : [];
  return {
    copies: [...classes, ...metadata].map((name) => ({
      from: path.join(output, name),
      to: path.join(set.output, name),
    })),
    since,
    newest: Math.max(...sources.map((source) => statSync(liveOf(request, source)).mtimeMs)),
  };
}

function moduleSets(request: BuiltRequest, module: Module): Sets {
  require_(module.kotlin === undefined);
  const main = compiled(request, module, {
    phase: 'compile/default-compile',
    roots: module.sourceRoots,
    output: module.outputDirectory,
  });
  const test = compiled(request, module, {
    phase: 'testCompile/default-testCompile',
    roots: module.testSourceRoots,
    output: module.testOutputDirectory,
  });
  return { module, main, test };
}

function requireBuiltAfterUpstream(reactor: readonly Module[], sets: readonly Sets[]): void {
  const requires = new Map(reactor.map((module) => [module.coordinates, module.requires]));
  const newest = new Map(sets.map(({ module, main }) => [module.coordinates, main.newest]));
  for (const { module, main, test } of sets) {
    const upstream = new Set(module.requires);
    for (const coordinates of upstream) {
      requires.get(coordinates)?.forEach((next) => upstream.add(next));
    }
    const changed = Math.max(0, ...[...upstream].map((name) => newest.get(name) ?? 0));
    require_(main.since >= changed && test.since >= Math.max(changed, main.newest));
  }
}

function copiesOf(request: BuiltRequest, { module, main, test }: Sets): Copy[] {
  const generated = GENERATED.map((name) => path.join(module.buildDirectory, name))
    .map((to) => ({ from: liveOf(request, to), to }))
    .filter(({ from }) => existsSync(from));
  return [...main.copies, ...test.copies, ...generated];
}

function mavenSettings(checkout: string): string[] {
  const folder = path.join(checkout, '.mvn');
  return ['maven.config', 'jvm.config', 'extensions.xml']
    .map((name) => path.join(folder, name))
    .filter((file) => existsSync(file));
}

function outputsOf(module: Module): string[] {
  return [
    module.outputDirectory,
    module.testOutputDirectory,
    ...GENERATED.map((name) => path.join(module.buildDirectory, name)),
  ];
}

function requireNoOutputs({ checkout, reactor }: BuiltRequest): void {
  for (const output of reactor.flatMap(outputsOf)) {
    require_(isStrictlyInside(checkout, output) && !existsSync(output));
  }
}

function plan(request: BuiltRequest): Copy[] {
  requireNoOutputs(request);
  const jars = request.reactor.filter(({ packaging }) => packaging !== 'pom');
  const sets = jars.map((module) => {
    require_(module.kotlin === undefined);
    return moduleSets(request, module);
  });
  const since = Math.min(...sets.flatMap(({ main, test }) => [main.since, test.since]));
  require_(Number.isFinite(since));
  requireBuiltAfterUpstream(request.reactor, sets);
  const buildFiles = [
    ...request.reactor.map(({ pomFile }) => pomFile),
    ...mavenSettings(request.checkout),
  ];
  for (const file of buildFiles) {
    requireUnchanged(request, file, since);
  }
  return sets.flatMap((set) => copiesOf(request, set));
}

function freshCopies(request: BuiltRequest): Copy[] | undefined {
  try {
    return plan(request);
  } catch (error) {
    if (error instanceof Stale) {
      return undefined;
    }
    throw error;
  }
}

export function placeBuiltOutputs(request: BuiltRequest): BuiltOutputs | undefined {
  const copies = freshCopies(request);
  if (copies === undefined) {
    return undefined;
  }
  const targets = request.reactor.flatMap(outputsOf);
  for (const { from, to } of copies) {
    cpSync(from, to, { recursive: true, preserveTimestamps: true });
  }
  return {
    discard: () => {
      for (const target of targets) {
        rmSync(target, { recursive: true, force: true });
      }
    },
  };
}
