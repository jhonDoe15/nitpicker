import type { NearPair } from '../near-types.mts';

const EXAMPLE_FOLDER =
  /^(?:examples?|samples|demos?|quickstarts?|tutorials?|.+-(?:examples?|samples?|demos?|quickstarts?|tutorials?))$/iu;
const BENCHMARK_FOLDER = /^(?:.+-)?(?:benchmarks?|microbench|jmh)$/iu;
const EXAMPLE_PACKAGE = /^(?:examples|samples)$/u;
const JVM_ROOT = /^(?:.*\/)?src\/[^/]+\/(?:java|kotlin|scala|groovy)(?=\/)/u;

function lastPlace(folders: readonly string[], pattern: RegExp): number {
  return folders.findLastIndex((folder) => pattern.test(folder));
}

function exampleProgram(file: string): string | undefined {
  const parts = file.split('/');
  const folders = parts.slice(0, -1);
  const above = JVM_ROOT.exec(file)?.[0].split('/') ?? folders;
  if (lastPlace(above, BENCHMARK_FOLDER) !== -1) {
    return file;
  }
  const folder = lastPlace(above, EXAMPLE_FOLDER);
  const place = folder === -1 ? lastPlace(folders, EXAMPLE_PACKAGE) : folder;
  const depth = parts[place]?.toLowerCase().endsWith('s') === true ? 2 : 1;
  return place === -1 ? undefined : parts.slice(0, place + depth).join('/');
}

export function areExamplePrograms([here, other]: NearPair): boolean {
  const left = exampleProgram(here.file);
  const right = exampleProgram(other.file);
  return left !== undefined && right !== undefined && left !== right;
}
