import { engineEnvironment } from '../../../../shared/engine/engine-environment.config.mts';
import { functionSpans, outermostSpan } from '../../../../shared/engine/spans/function-spans.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import type { ReportEntry } from '../../../../shared/values/findings.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';
import { languageSpanCommands } from '../../../languages/descriptors.mts';

function lineOf(finding: ReportEntry): number | undefined {
  const line = fieldOf(finding['location'], 'line');
  return typeof line === 'number' ? line : undefined;
}

function isPlaced(finding: ReportEntry): boolean {
  return finding.classification === 'enforceable' && lineOf(finding) !== undefined;
}

export function withEnclosingFunctions<T extends ReportEntry>(
  findings: T[],
  root: string | undefined,
  environment: Environment = engineEnvironment(),
): T[] {
  const files = new Set(findings.filter(isPlaced).map((finding) => textOf(finding.path)));
  if (root === undefined || files.size === 0) {
    return findings;
  }
  const spans = functionSpans([...files], { root, environment, commands: languageSpanCommands() });
  return findings.map((finding) => {
    const line = isPlaced(finding) ? lineOf(finding) : undefined;
    const enclosingFunction =
      line === undefined ? undefined : outermostSpan(spans.get(textOf(finding.path)) ?? [], line);
    return enclosingFunction === undefined ? finding : { ...finding, enclosingFunction };
  });
}
