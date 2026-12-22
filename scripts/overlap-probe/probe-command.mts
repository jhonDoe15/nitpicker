export type ProbeDrift = {
  readonly added: readonly string[];
  readonly removed: readonly string[];
  readonly formatted: boolean;
  readonly closedGaps: readonly string[];
};

export type ProbeSteps = {
  readonly drift: () => ProbeDrift;
  readonly regenerate: () => void;
  readonly report: (drift: ProbeDrift) => void;
};

function isStale(drift: ProbeDrift): boolean {
  return !drift.formatted || drift.closedGaps.length > 0;
}

export function probeCommand(argv: readonly string[], steps: ProbeSteps): number {
  if (!argv.includes('--check')) {
    steps.regenerate();
    return 0;
  }
  const drift = steps.drift();
  if (!isStale(drift)) {
    return 0;
  }
  steps.report(drift);
  return 1;
}
