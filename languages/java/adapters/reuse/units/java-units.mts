import { readJvmUnits as untypedReadJvmUnits } from '../../near-duplicates/jvm-trees.mts';
import { engineJavaUnits } from './engine-units.mts';

type UnitRecord = Readonly<Record<string, unknown>>;

const readJvmUnits: (projectRoot: string, files: readonly string[]) => UnitRecord[] =
  untypedReadJvmUnits;

function readUnits(projectRoot: string, files: readonly string[]): Map<unknown, UnitRecord[]> {
  const read = new Map<unknown, UnitRecord[]>();
  for (const unit of files.length === 0 ? [] : readJvmUnits(projectRoot, files)) {
    const units = read.get(unit['file']) ?? [];
    units.push(unit);
    read.set(unit['file'], units);
  }
  return read;
}

/**
 * The near-duplicate unit facts of the Java and Kotlin files: Java from the engine, and
 * web-tree-sitter for Kotlin, for a Java file the engine hands back, and for every file when the
 * engine is off or fails.
 */
export function javaUnitFacts(projectRoot: string, files: readonly string[]): UnitRecord[] {
  const sources = files.filter((file) => /\.(?:java|kt)$/u.test(file));
  const fromEngine = engineJavaUnits(
    projectRoot,
    sources.filter((file) => file.endsWith('.java')),
  );
  const fallback = readUnits(
    projectRoot,
    sources.filter((file) => fromEngine?.has(file) !== true),
  );
  return sources.flatMap((file) => {
    const units: readonly UnitRecord[] = fromEngine?.get(file) ?? fallback.get(file) ?? [];
    return units.map(({ file: unitFile, name, start, end, tokens, final, tree }) => ({
      file: unitFile,
      name,
      start,
      end,
      tokens,
      final,
      tree,
    }));
  });
}
