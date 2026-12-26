import { createIdentityCounter } from '../../../shared/ingest/report-records.mts';

const LINE_REFERENCE = /\s+(?:on|from) line \d+/g;

export function withoutLineNumbers(subject: string): string {
  return subject.replace(LINE_REFERENCE, '');
}

type IdentityParts = { path: string; rule: string; subject: string };

export function createIdentities(): (parts: IdentityParts) => string {
  const counters = new Map<string, (identity: string) => string>();
  return ({ path, rule, subject }: IdentityParts) => {
    const key = JSON.stringify([path, rule]);
    const counter = counters.get(key) ?? createIdentityCounter();
    counters.set(key, counter);
    return counter(withoutLineNumbers(subject));
  };
}
