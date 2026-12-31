import { readJvmUnits } from '../../near-duplicates/jvm-trees.mts';
import type { EngineReuse } from './engine-reuse.mts';

type UnitRecord = Readonly<Record<string, unknown>>;

function readUnits(projectRoot: string, files: readonly string[]): Map<unknown, UnitRecord[]> {
  const units = files.length === 0 ? [] : readJvmUnits(projectRoot, files);
  return Map.groupBy<unknown, UnitRecord>(units, (unit) => unit['file']);
}

/**
 * The near-duplicate unit facts of the Java and Kotlin files: Java from the engine, and
 * web-tree-sitter for Kotlin and for a Java file the engine handed back.
 */
export function javaUnitFacts(
  projectRoot: string,
  files: readonly string[],
  { units, testCode }: Pick<EngineReuse, 'units' | 'testCode'>,
): UnitRecord[] {
  const fallback = readUnits(
    projectRoot,
    files.filter((file) => !units.has(file)),
  );
  const tests = new Set(testCode);
  return files.flatMap((source) => {
    const found: readonly UnitRecord[] = units.get(source) ?? fallback.get(source) ?? [];
    return found.map(({ file, name, start, end, tokens, final, tree }) => ({
      file,
      name,
      start,
      end,
      tokens,
      final,
      tree,
      ...(tests.has(source) ? { test: true } : {}),
    }));
  });
}
