import {
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  statSync,
} from 'node:fs';
import path from 'node:path';
import { isStrictlyInside } from '../../../../../shared/filesystem.mts';
import {
  classOf,
  demand,
  liveOf,
  requireUnchangedSince,
  type BuiltRequest,
  type Module,
} from './freshness.mts';

export type { BuiltRequest } from './freshness.mts';
export type BuiltOutputs = { readonly discard: () => void };

const JAVA = '.java';
const CLASSLESS = new Set(['package-info.java', 'module-info.java']);
const METADATA = 'META-INF';
const SETS = [
  {
    goal: 'compile',
    execution: 'default-compile',
    generated: 'generated-sources',
    annotations: 'generated-sources/annotations',
    roots: 'sourceRoots',
    output: 'outputDirectory',
  },
  {
    goal: 'testCompile',
    execution: 'default-testCompile',
    generated: 'generated-test-sources',
    annotations: 'generated-test-sources/test-annotations',
    roots: 'testSourceRoots',
    output: 'testOutputDirectory',
  },
] as const;

type Copy = { readonly from: string; readonly to: string };
type Compiled = {
  readonly copies: Copy[];
  readonly folders: string[];
  readonly builtAt: number;
};
type CompileSet = (typeof SETS)[number];

function listed(file: string): string[] {
  return readFileSync(file, 'utf8')
    .split(/\r?\n/u)
    .filter((line) => line !== '');
}

function javaFiles(root: string): string[] {
  return existsSync(root)
    ? readdirSync(root, { recursive: true, encoding: 'utf8' })
        .filter((name) => name.endsWith(JAVA))
        .map((name) => path.join(root, name))
    : [];
}

function statusOf(request: BuiltRequest, module: Module, set: CompileSet): string {
  const goal = liveOf(
    request,
    path.join(module.buildDirectory, 'maven-status/maven-compiler-plugin', set.goal),
  );
  demand(!existsSync(goal) || readdirSync(goal).every((name) => name === set.execution));
  return path.join(goal, set.execution);
}

function generatedOutputs(
  request: BuiltRequest,
  module: Module,
  { set, produced }: { readonly set: CompileSet; readonly produced: ReadonlySet<string> },
): Pick<Compiled, 'copies' | 'folders'> {
  const annotations = path.join(module.buildDirectory, set.annotations);
  const live = liveOf(request, annotations);
  const others = javaFiles(liveOf(request, path.join(module.buildDirectory, set.generated)));
  demand(others.every((file) => isStrictlyInside(live, file)));
  return {
    copies: javaFiles(live)
      .filter((file) => produced.has(classOf(file, [live])))
      .map((from) => ({ from, to: path.join(annotations, path.relative(live, from)) })),
    folders: existsSync(live) ? [annotations] : [],
  };
}

function compiled(request: BuiltRequest, module: Module, set: CompileSet): Compiled {
  const roots = module[set.roots].filter((root) => !isStrictlyInside(module.buildDirectory, root));
  const sources = roots.flatMap(javaFiles);
  const status = statusOf(request, module, set);
  const inputs = path.join(status, 'inputFiles.lst');
  const build = liveOf(request, module.buildDirectory);
  const all = sources.length === 0 && !existsSync(inputs) ? [] : listed(inputs);
  const annotations = path.join(build, set.annotations);
  const recorded = all.filter((file) => !isStrictlyInside(build, file));
  demand(
    all.every((file) => !isStrictlyInside(build, file) || isStrictlyInside(annotations, file)),
  );
  demand(recorded.length === sources.length);
  const classes = sources.length === 0 ? [] : listed(path.join(status, 'createdFiles.lst'));
  const produced = new Set(classes);
  const known = new Set(recorded);
  for (const source of sources) {
    demand(known.has(liveOf(request, source)));
    demand(CLASSLESS.has(path.basename(source)) || produced.has(classOf(source, roots)));
  }
  const output = liveOf(request, module[set.output]);
  const written = classes.map((name) => statSync(path.join(output, name)).mtimeMs);
  if (classes.length > 0) {
    const listedAt = statSync(path.join(status, 'createdFiles.lst')).mtimeMs;
    demand(written.every((time) => time <= listedAt));
    written.push(statSync(inputs).mtimeMs);
  }
  const metadata = classes.length > 0 && existsSync(path.join(output, METADATA)) ? [METADATA] : [];
  const copies = [...classes, ...metadata].map((name) => ({
    from: path.join(output, name),
    to: path.join(module[set.output], name),
  }));
  const generated = generatedOutputs(request, module, { set, produced });
  return {
    copies: [...copies, ...generated.copies],
    folders: generated.folders,
    builtAt: written.reduce((oldest, time) => Math.min(oldest, time), Number.POSITIVE_INFINITY),
  };
}

function outputsOf(module: Module): string[] {
  return SETS.flatMap((set) => [
    module[set.output],
    path.join(module.buildDirectory, set.generated),
  ]);
}

function plan(request: BuiltRequest): Pick<Compiled, 'copies' | 'folders'> {
  const { checkout, reactor } = request;
  for (const output of reactor.flatMap(outputsOf)) {
    demand(isStrictlyInside(checkout, output) && !existsSync(output));
  }
  const builtAt = new Map<Module, number>();
  const copies: Copy[] = [];
  const folders: string[] = [];
  for (const module of reactor.filter(({ packaging }) => packaging !== 'pom')) {
    demand(module.kotlin === undefined);
    const sets = SETS.map((set) => compiled(request, module, set));
    copies.push(...sets.flatMap((set) => set.copies));
    folders.push(...sets.flatMap((set) => set.folders));
    builtAt.set(module, Math.min(...sets.map((set) => set.builtAt)));
  }
  requireUnchangedSince(request, builtAt);
  return { copies, folders };
}

export function placeBuiltOutputs(request: BuiltRequest): BuiltOutputs | undefined {
  const placed: string[] = [];
  const discard = (): void => {
    for (const target of placed.filter((output) => existsSync(output))) {
      rmSync(target, { recursive: true, force: true });
    }
  };
  try {
    const { copies, folders } = plan(request);
    placed.push(...request.reactor.flatMap(outputsOf));
    for (const folder of folders) {
      mkdirSync(folder, { recursive: true });
    }
    for (const { from, to } of copies) {
      cpSync(from, to, { recursive: true, preserveTimestamps: true });
    }
  } catch {
    discard();
    return undefined;
  }
  return { discard };
}
