import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { isStrictlyInside } from '../../../../../shared/filesystem.mts';
import { classOf, demand, liveOf, type BuiltRequest, type Module } from './freshness.mts';

const JAVA = '.java';
const CLASSLESS = new Set(['package-info.java', 'module-info.java']);
const METADATA = 'META-INF';

export const SETS = [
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
export type Compiled = {
  readonly copies: Copy[];
  readonly folders: string[];
  readonly builtAt: number;
};

type CompileSet = (typeof SETS)[number];
type Records = {
  readonly inputs: readonly string[];
  readonly classes: readonly string[];
  readonly builtAt: number;
};
type Sources = { readonly files: readonly string[]; readonly roots: readonly string[] };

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

function oldestOutput(
  output: string,
  classes: readonly string[],
  records: { readonly inputs: string; readonly created: string },
): number {
  const listedAt = statSync(records.created).mtimeMs;
  let oldest = statSync(records.inputs).mtimeMs;
  for (const name of classes) {
    const file = path.resolve(output, name);
    if (!file.startsWith(`${output}${path.sep}`)) {
      throw new Error(`${records.created} lists a class outside the output folder: ${name}`);
    }
    const written = statSync(file).mtimeMs;
    demand(written <= listedAt);
    oldest = Math.min(oldest, written);
  }
  return oldest;
}

function recordsOf(status: string, output: string, { files }: Sources): Records {
  const inputs = path.join(status, 'inputFiles.lst');
  if (files.length === 0) {
    const left = existsSync(inputs) ? listed(inputs) : [];
    return { inputs: left, classes: [], builtAt: Number.POSITIVE_INFINITY };
  }
  const created = path.join(status, 'createdFiles.lst');
  const classes = listed(created);
  const builtAt =
    classes.length === 0
      ? Number.POSITIVE_INFINITY
      : oldestOutput(output, classes, { inputs, created });
  return { inputs: listed(inputs), classes, builtAt };
}

function requireSources(
  request: BuiltRequest,
  { files, roots }: Sources,
  { classes, recorded }: { readonly classes: readonly string[]; readonly recorded: string[] },
): void {
  demand(recorded.length === files.length);
  const known = new Set(recorded);
  const produced = new Set(classes);
  for (const source of files) {
    demand(known.has(liveOf(request, source)));
    demand(CLASSLESS.has(path.basename(source)) || produced.has(classOf(source, roots)));
  }
}

function requireGenerated(
  request: BuiltRequest,
  module: Module,
  { set, inputs }: { readonly set: CompileSet; readonly inputs: readonly string[] },
): string {
  const build = liveOf(request, module.buildDirectory);
  const annotations = path.join(build, set.annotations);
  const made = javaFiles(path.join(build, set.generated));
  const used = inputs.filter((file) => isStrictlyInside(build, file));
  demand([...made, ...used].every((file) => isStrictlyInside(annotations, file)));
  return annotations;
}

function generatedOutputs(
  live: string,
  to: string,
  classes: readonly string[],
): Pick<Compiled, 'copies' | 'folders'> {
  const produced = new Set(classes);
  return {
    copies: javaFiles(live)
      .filter((file) => produced.has(classOf(file, [live])))
      .map((from) => ({ from, to: path.join(to, path.relative(live, from)) })),
    folders: existsSync(live) ? [to] : [],
  };
}

export function compiledSet(request: BuiltRequest, module: Module, set: CompileSet): Compiled {
  const roots = module[set.roots].filter((root) => !isStrictlyInside(module.buildDirectory, root));
  const sources = { files: roots.flatMap(javaFiles), roots };
  const output = liveOf(request, module[set.output]);
  const records = recordsOf(statusOf(request, module, set), output, sources);
  const build = liveOf(request, module.buildDirectory);
  const recorded = records.inputs.filter((file) => !isStrictlyInside(build, file));
  requireSources(request, sources, { classes: records.classes, recorded });
  const live = requireGenerated(request, module, { set, inputs: records.inputs });
  const to = path.join(module.buildDirectory, set.annotations);
  const generated = generatedOutputs(live, to, records.classes);
  const metadata =
    records.classes.length > 0 && existsSync(path.join(output, METADATA)) ? [METADATA] : [];
  const copies = [...records.classes, ...metadata].map((name) => ({
    from: path.join(output, name),
    to: path.join(module[set.output], name),
  }));
  return {
    copies: [...copies, ...generated.copies],
    folders: generated.folders,
    builtAt: records.builtAt,
  };
}
