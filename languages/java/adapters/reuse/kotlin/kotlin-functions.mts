import { treeJson } from '../../../../../shared/near-duplicates/tree/json/tree-json.mts';
import { readJvmUnits } from '../../near-duplicates/jvm-trees.mts';
import type { Unit } from '../../near-duplicates/jvm-types.mts';

function functionJson({ name, start, end, tokens, final, tree }: Unit): string {
  const fields = JSON.stringify({ name, start, end, tokens, final }).slice(0, -1);
  return `${fields},"tree":${treeJson(tree)}}`;
}

/** The functions of each Kotlin file as a JSON list. The engine has no parser for them. */
export function kotlinFunctions(
  projectRoot: string,
  files: readonly string[],
): ReadonlyMap<string, string> {
  const kotlin = files.filter((file) => file.endsWith('.kt'));
  const units = kotlin.length === 0 ? [] : readJvmUnits(projectRoot, kotlin);
  const byFile = Map.groupBy(units, ({ file }) => file);
  return new Map(
    kotlin.map((file) => [file, `[${(byFile.get(file) ?? []).map(functionJson).join(',')}]`]),
  );
}
