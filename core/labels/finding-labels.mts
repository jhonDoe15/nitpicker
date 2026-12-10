import { entryForFinding, referenceLinks } from '../../shared/reference/store.mts';
import type { EntryIndex, RuleEntry } from '../../shared/reference/typed/entry-types.mts';
import { goLabels } from './go-labels.mts';
import { rustLabels } from '../../languages/rust/catalog/rust-labels.mts';
import { LABELS } from './taxonomy.mts';
import { textOf, textsOf } from '../../shared/values/readers.mts';

type Labels = readonly string[];
type Located = { readonly tool?: unknown; readonly rule?: unknown; readonly labels?: unknown };

export type LabelsOf = (finding: Located) => Labels;

type AreaOf = (tool: string) => string;

type LabelerSource = { readonly areaOf: AreaOf; readonly index?: () => EntryIndex };

const TESTS: Labels = ['tests'];
const AREA_LABELS: ReadonlyMap<string, Labels> = new Map([
  ['format', ['style']],
  ['types', ['bug']],
  ['tests', TESTS],
  ['coverage', TESTS],
  ['crap', TESTS],
  ['mutation', TESTS],
]);
const FALLBACK: Labels = ['maintainability'];

export function fallbackLabels(area: string): Labels {
  return AREA_LABELS.get(area) ?? FALLBACK;
}

function entryLabels(index: EntryIndex, tool: string, rule: string): Labels | undefined {
  const labels = (entryForFinding(index, { tool, rule })?.labels ?? []).filter((label) =>
    LABELS.includes(label),
  );
  return labels.length === 0 ? undefined : labels;
}

const SHARED_LINKS = referenceLinks();

function referenceIndex(): EntryIndex {
  return SHARED_LINKS.index();
}

export function referenceEntryOf(tool: string, rule: string): RuleEntry | undefined {
  return entryForFinding(referenceIndex(), { tool, rule });
}

export function perRule<T>(compute: (tool: string, rule: string) => T): (finding: Located) => T {
  const cache = new Map<string, T>();
  return ({ tool, rule }) => {
    const toolName = textOf(tool ?? '');
    const ruleName = textOf(rule ?? '');
    const key = `${toolName}\0${ruleName}`;
    const known = cache.get(key);
    if (known !== undefined) {
      return known;
    }
    const value = compute(toolName, ruleName);
    cache.set(key, value);
    return value;
  };
}

function ownLabels(finding: Located): Labels | undefined {
  const custom = typeof finding.rule === 'string' && finding.rule.startsWith('custom/');
  const labels = custom && Array.isArray(finding.labels) ? textsOf(finding.labels) : [];
  return labels.length === 0 ? undefined : labels;
}

export function findingLabeler({ areaOf, index = referenceIndex }: LabelerSource): LabelsOf {
  const byRule = perRule(
    (toolName, ruleName) =>
      goLabels(toolName, ruleName) ??
      rustLabels(toolName, ruleName) ??
      entryLabels(index(), toolName, ruleName) ??
      fallbackLabels(areaOf(toolName)),
  );
  return (finding) => ownLabels(finding) ?? byRule(finding);
}

export function withLabels<T extends Located>(findings: readonly T[], labelsOf: LabelsOf): T[] {
  return findings.map((finding) => ({ ...finding, labels: [...labelsOf(finding)] }));
}

export function labelCounts(
  findings: readonly { readonly labels?: unknown }[],
): Record<string, number> {
  const counts = new Map<string, number>();
  for (const finding of findings) {
    for (const label of textsOf(finding.labels)) {
      counts.set(label, (counts.get(label) ?? 0) + 1);
    }
  }
  return Object.fromEntries(
    LABELS.flatMap((label) => {
      const count = counts.get(label);
      return count === undefined ? [] : [[label, count]];
    }),
  );
}
