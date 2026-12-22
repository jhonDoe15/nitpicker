import { existsSync, readFileSync, statSync } from 'node:fs';
import { pathInside as untypedPathInside } from '../../../../../shared/filesystem.mts';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { keepResults } from '../../jpa/jpa-source-filters.mts';
import type { SarifLog, SarifResult } from '../../jpa/jpa-types.mts';
import type { JavaFinding } from '../../typed/java-values.mts';

const pathInside: (root: string, relative: string) => string | undefined = untypedPathInside;

/** The SARIF property that marks a result the engine reported, not the SpotBugs JVM. */
export const ENGINE_RESULT = 'nitpicker/engine';
const RULE = 'processing-error';
const LISTED = 5;

function uriOf(result: SarifResult): unknown {
  return result.locations?.[0]?.physicalLocation?.artifactLocation?.uri;
}

function readLineCount(file: string): number {
  if (!statSync(file).isFile()) {
    return Infinity;
  }
  const lines = readFileSync(file, 'utf8').split(/\r\n?|\n/u);
  return lines.at(-1) === '' ? lines.length - 1 : lines.length;
}

function countLines(file: string): number {
  return valueOr(() => readLineCount(file), Infinity);
}

function lastSourceLine(file: string, counts: Map<string, number>): number {
  const cached = counts.get(file);
  if (cached !== undefined) {
    return cached;
  }
  const count = countLines(file);
  counts.set(file, count);
  return count;
}

function lineOf(result: SarifResult): unknown {
  return fieldOf(result.locations?.[0]?.physicalLocation?.region, 'startLine');
}

function outsideKotlinSource(
  result: SarifResult,
  file: string,
  counts: Map<string, number>,
): boolean {
  const line = lineOf(result);
  return typeof line === 'number' && (line < 1 || line > lastSourceLine(file, counts));
}

function generatedBytecode(
  result: SarifResult,
  file: string,
  counts: Map<string, number>,
): boolean {
  if (file.endsWith('.groovy')) {
    return generatedGroovyMember(result);
  }
  return (
    (file.endsWith('.kt') || file.endsWith('.kts')) && outsideKotlinSource(result, file, counts)
  );
}

function dollarMember(result: SarifResult): boolean {
  const qualified = result.locations?.[0]?.logicalLocations?.[0]?.fullyQualifiedName ?? '';
  const [signature = ''] = qualified.split('(', 1);
  return signature.slice(signature.lastIndexOf('.') + 1).startsWith('$');
}

function generatedGroovyMember(result: SarifResult): boolean {
  const line = lineOf(result);
  return typeof line !== 'number' || line < 1 || dollarMember(result);
}

function fromEngine(result: SarifResult): boolean {
  return fieldOf(result['properties'], ENGINE_RESULT) === true;
}

function unplacedFinding(dropped: readonly SarifResult[]): JavaFinding {
  const named = dropped
    .slice(0, LISTED)
    .map((result) => `${String(result.ruleId)} in ${String(uriOf(result))}`);
  const more = dropped.length > LISTED ? ` and ${String(dropped.length - LISTED)} more` : '';
  return {
    tool: 'spotbugs',
    rule: RULE,
    path: '.',
    identity: `${RULE}:spotbugs-engine-places`,
    message:
      `nitpicker placed ${String(dropped.length)} engine SpotBugs findings in files that do not exist, so they ` +
      `are not shown: ${named.join(', ')}${more}`,
    classification: 'descriptive',
  };
}

/**
 * The report without results on classes that have no source in the project. SpotBugs reports classes
 * it was handed without their source (generated code), which is expected and dropped quietly. The
 * engine reads only sources, so an engine result in a missing file was placed wrongly: those are
 * counted in a processing error instead of vanishing.
 */
export function withoutClassesWithoutSource(
  log: SarifLog,
  projectRoot: string,
): { readonly log: SarifLog; readonly unplaced: readonly JavaFinding[] } {
  const counts = new Map<string, number>();
  const dropped: SarifResult[] = [];
  const kept = keepResults(log, (result) => {
    const uri = uriOf(result);
    if (typeof uri !== 'string') {
      return true;
    }
    const file = pathInside(projectRoot, uri);
    if (file !== undefined && existsSync(file)) {
      return fromEngine(result) || !generatedBytecode(result, file, counts);
    }
    if (fromEngine(result)) {
      dropped.push(result);
    }
    return false;
  });
  return { log: kept, unplaced: dropped.length === 0 ? [] : [unplacedFinding(dropped)] };
}
