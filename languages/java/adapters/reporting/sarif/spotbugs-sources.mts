import { existsSync } from 'node:fs';
import { pathInside as untypedPathInside } from '../../../../../shared/filesystem.mts';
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

function hasProjectSource(result: SarifResult, projectRoot: string): boolean {
  const uri = uriOf(result);
  if (typeof uri !== 'string') {
    return true;
  }
  const full = pathInside(projectRoot, uri);
  return full !== undefined && existsSync(full);
}

function generatedGroovyMember(result: SarifResult): boolean {
  const location = result.locations?.[0];
  const line = fieldOf(location?.physicalLocation?.region, 'startLine');
  if (typeof line !== 'number' || line < 1) {
    return true;
  }
  const qualified = location?.logicalLocations?.[0]?.fullyQualifiedName ?? '';
  const [signature = ''] = qualified.split('(', 1);
  return signature.slice(signature.lastIndexOf('.') + 1).startsWith('$');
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
  const dropped: SarifResult[] = [];
  const kept = keepResults(log, (result) => {
    const found = hasProjectSource(result, projectRoot);
    if (!found && fromEngine(result)) {
      dropped.push(result);
    }
    const uri = uriOf(result);
    return found && !(typeof uri === 'string' && uri.endsWith('.groovy') && generatedGroovyMember(result));
  });
  return { log: kept, unplaced: dropped.length === 0 ? [] : [unplacedFinding(dropped)] };
}
