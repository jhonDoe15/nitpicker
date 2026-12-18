export const IMPACT: Readonly<Record<string, number>> = {
  'impact: high': 1,
  'impact: medium': 0.4,
  'impact: small': 0.1,
};

export const CONFIDENCE: Readonly<Record<string, number>> = {
  'confidence: measured': 1,
  'confidence: estimated': 0.7,
  'confidence: guess': 0.4,
};

export const SIZE: Readonly<Record<string, number>> = {
  'size: XS': 1,
  'size: S': 2,
  'size: M': 4,
  'size: L': 8,
  'size: XL': 16,
};

export const BUCKETS: readonly { readonly label: string; readonly floor: number }[] = [
  { label: 'score: 0.4+', floor: 0.4 },
  { label: 'score: 0.28+', floor: 0.28 },
  { label: 'score: 0.2+', floor: 0.2 },
  { label: 'score: 0.14+', floor: 0.14 },
  { label: 'score: 0.1+', floor: 0.1 },
  { label: 'score: 0.07+', floor: 0.07 },
  { label: 'score: 0.05+', floor: 0.05 },
  { label: 'score: 0.035+', floor: 0.035 },
  { label: 'score: 0.025+', floor: 0.025 },
  { label: 'score: 0.0175+', floor: 0.0175 },
  { label: 'score: under 0.0175', floor: 0 },
];

const SCORE_PREFIX = 'score: ';
const PRECISION = 1e-9;

export type Scored = {
  readonly score: number | undefined;
  readonly missing: readonly string[];
  readonly conflicts: readonly string[];
};

function pick(labels: readonly string[], weights: Readonly<Record<string, number>>): number[] {
  return labels.flatMap((label) => (label in weights ? [weights[label] as number] : []));
}

function axis(
  name: string,
  values: readonly number[],
  missing: string[],
  conflicts: string[],
  high: boolean,
) {
  if (values.length === 0) missing.push(name);
  if (values.length > 1) conflicts.push(name);
  if (values.length === 0) return 0;
  return high ? Math.max(...values) : Math.min(...values);
}

export function effectiveSize(size: number, openBlockers: number): number {
  return size * (1 + Math.log2(1 + Math.max(0, openBlockers)));
}

export function scoreOf(labels: readonly string[], openBlockers: number): Scored {
  const missing: string[] = [];
  const conflicts: string[] = [];
  const impact = axis('impact', pick(labels, IMPACT), missing, conflicts, true);
  const confidence = axis('confidence', pick(labels, CONFIDENCE), missing, conflicts, true);
  const size = axis('size', pick(labels, SIZE), missing, conflicts, false);
  const score =
    missing.length > 0 ? undefined : (impact * confidence) / effectiveSize(size, openBlockers);
  return { score, missing, conflicts };
}

export function bucketOf(score: number): string {
  const bucket = BUCKETS.find((candidate) => score + PRECISION >= candidate.floor);
  return (bucket ?? (BUCKETS.at(-1) as { label: string })).label;
}

export type LabelChange = { readonly add: readonly string[]; readonly remove: readonly string[] };

export function scoreLabelChange(
  labels: readonly string[],
  score: number | undefined,
): LabelChange {
  const current = labels.filter((label) => label.startsWith(SCORE_PREFIX));
  const wanted = score === undefined ? [] : [bucketOf(score)];
  return {
    add: wanted.filter((label) => !current.includes(label)),
    remove: current.filter((label) => !wanted.includes(label)),
  };
}
