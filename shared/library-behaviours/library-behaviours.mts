import BEHAVIOURS from './behaviours.json' with { type: 'json' };

export type BehaviourId = keyof typeof BEHAVIOURS;
export type BehaviourAnswer = 'holds' | 'differs' | 'unknown';

export type Release = readonly [major: number, minor: number, patch: number];

type Behaviour = {
  readonly library: string;
  readonly versions: string;
  readonly behaviour: string;
  readonly otherwise: string;
  readonly rules: readonly string[];
};

const RELEASE = /^(\d+)\.(\d+)\.(\d+)(?:[-+].*)?$/u;
const BOUND = /^(>=|<)(\d+\.\d+\.\d+)$/u;

export function parseRelease(version: string): Release | undefined {
  const match = RELEASE.exec(version);
  return match === null ? undefined : [Number(match[1]), Number(match[2]), Number(match[3])];
}

export function isBefore(left: Release, right: Release): boolean {
  const [major, minor, patch] = right;
  if (left[0] !== major) {
    return left[0] < major;
  }
  return left[1] === minor ? left[2] < patch : left[1] < minor;
}

function isWithin(release: Release, bound: string): boolean {
  const [, operator, version = ''] = BOUND.exec(bound) ?? [];
  const limit = parseRelease(version);
  if (limit === undefined) {
    throw new Error(`${bound} is not a version bound such as >=1.2.3 or <2.0.0`);
  }
  return isBefore(release, limit) === (operator === '<');
}

export function rangeAnswer(versions: string, version: string | undefined): BehaviourAnswer {
  const release = parseRelease(version ?? '');
  if (release === undefined) {
    return 'unknown';
  }
  const holds = versions.split('||').some((range) =>
    range
      .trim()
      .split(/\s+/u)
      .every((bound) => isWithin(release, bound)),
  );
  return holds ? 'holds' : 'differs';
}

export function libraryIn(ecosystem: string, id: BehaviourId): string {
  const behaviour = BEHAVIOURS[id];
  if (behaviour.ecosystem !== ecosystem) {
    throw new Error(`${id} is about ${behaviour.ecosystem}, not ${ecosystem}`);
  }
  return behaviour.library;
}

export function versionsOf(id: BehaviourId): string {
  return BEHAVIOURS[id].versions;
}

export function behaviourAnswer(id: BehaviourId, version: string | undefined): BehaviourAnswer {
  return rangeAnswer(versionsOf(id), version);
}

export function behavioursOfRule(ruleId: string): Behaviour[] {
  return Object.values<Behaviour>(BEHAVIOURS).filter(({ rules }) => rules.includes(ruleId));
}

export function behavioursIn(ecosystem: string): (Behaviour & { readonly id: string })[] {
  return Object.entries<Behaviour & { readonly ecosystem: string }>(BEHAVIOURS)
    .filter(([, behaviour]) => behaviour.ecosystem === ecosystem)
    .map(([id, behaviour]) => ({ id, ...behaviour }));
}

export function ruledIds(): string[] {
  return Object.values<Behaviour>(BEHAVIOURS).flatMap(({ rules }) => [...rules]);
}
