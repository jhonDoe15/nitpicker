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

const CODE: Readonly<Record<string, number>> = {
  'code: much simpler': 4,
  'code: simpler': 2,
  'code: more complex': 0.5,
  'code: much more complex': 0.25,
};

export type Scored = {
  readonly score: number | undefined;
  readonly missing: readonly string[];
  readonly conflicts: readonly string[];
};

type Axis = {
  readonly name: string;
  readonly weights: Readonly<Record<string, number>>;
  readonly highest: boolean;
  readonly unlabelled?: number;
};

const AXES: readonly Axis[] = [
  { name: 'impact', weights: IMPACT, highest: true },
  { name: 'confidence', weights: CONFIDENCE, highest: true },
  { name: 'size', weights: SIZE, highest: false },
  { name: 'code', weights: CODE, highest: false, unlabelled: 1 },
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
      if (axis.unlabelled === undefined) {
        missing.push(axis.name);
      }
      return axis.unlabelled ?? 0;
    }
    if (values.length > 1) {
      conflicts.push(axis.name);
    }
    return pickWeight(values, axis.highest);
  });
  const [impact = 0, confidence = 0, size = 1, code = 1] = picked;
  const score =
    missing.length > 0
      ? undefined
      : (impact * confidence * code) / effectiveSize(size, openBlockers);
  return { score, missing, conflicts };
}
