const IMPACT: Readonly<Record<string, number>> = {
  'impact: high': 1,
  'impact: medium': 0.4,
  'impact: small': 0.1,
  'impact: negligible': 0.025,
};

const CONFIDENCE: Readonly<Record<string, number>> = {
  'confidence: measured': 1,
  'confidence: estimated': 0.7,
  'confidence: guess': 0.4,
};

const SIZE: Readonly<Record<string, number>> = {
  'size: XS': 1,
  'size: S': 2,
  'size: M': 4,
  'size: L': 8,
  'size: XL': 16,
};

export const LOWEST_BUCKET = 'score: under 0.0175';

const BUCKETS: readonly { readonly label: string; readonly floor: number }[] = [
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
];

const SCORE_PREFIX = 'score: ';
const PRECISION = 1e-9;

export type Scored = {
  readonly score: number | undefined;
  readonly missing: readonly string[];
  readonly conflicts: readonly string[];
};

type Axis = {
  readonly name: string;
  readonly weights: Readonly<Record<string, number>>;
  readonly highest: boolean;
};

const AXES: readonly Axis[] = [
  { name: 'impact', weights: IMPACT, highest: true },
  { name: 'confidence', weights: CONFIDENCE, highest: true },
  { name: 'size', weights: SIZE, highest: false },
];

function weightsOf(labels: readonly string[], weights: Readonly<Record<string, number>>): number[] {
  return labels.flatMap((label) => {
    const weight = weights[label];
    return weight === undefined ? [] : [weight];
  });
}

function pickWeight(values: readonly number[], highest: boolean): number {
  return values.reduce((best, value) => (highest ? Math.max(best, value) : Math.min(best, value)));
}

export function effectiveSize(size: number, openBlockers: number): number {
  return size * (1 + Math.log2(1 + Math.max(0, openBlockers)));
}

export function scoreOf(labels: readonly string[], openBlockers: number): Scored {
  const missing: string[] = [];
  const conflicts: string[] = [];
  const picked = AXES.map((axis) => {
    const values = weightsOf(labels, axis.weights);
    if (values.length === 0) {
      missing.push(axis.name);
      return 0;
    }
    if (values.length > 1) {
      conflicts.push(axis.name);
    }
    return pickWeight(values, axis.highest);
  });
  const [impact = 0, confidence = 0, size = 1] = picked;
  const score =
    missing.length > 0 ? undefined : (impact * confidence) / effectiveSize(size, openBlockers);
  return { score, missing, conflicts };
}

export function bucketOf(score: number): string {
  return BUCKETS.find((candidate) => score + PRECISION >= candidate.floor)?.label ?? LOWEST_BUCKET;
}

export type LabelChange = { readonly add: readonly string[]; readonly remove: readonly string[] };

export function scoreLabelChange(
  labels: readonly string[],
  score: number | undefined,
): LabelChange {
  const current = new Set(labels.filter((label) => label.startsWith(SCORE_PREFIX)));
  const wanted = new Set(score === undefined ? [] : [bucketOf(score)]);
  return {
    add: [...wanted].filter((label) => !current.has(label)),
    remove: [...current].filter((label) => !wanted.has(label)),
  };
}
