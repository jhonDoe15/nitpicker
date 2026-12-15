import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { INVERSE_ONE_TO_ONE_ADVICE, withInverseOneToOneAdvice } from './inverse-one-to-one.mts';
import type { JavaFinding } from '../typed/java-values.mts';

const TENANT = `package demo;

@Entity
class Tenant {
  @OneToOne(mappedBy = "tenant", cascade = CascadeType.ALL)
  Settings settings;
  @OneToOne(fetch = FetchType.LAZY,
      mappedBy = "tenant")
  Profile profile;
  @OneToOne
  @JoinColumn(name = "plan_id")
  Plan plan;
  @ManyToOne
  Region region;
  // @OneToOne(mappedBy = "tenant")
  @OneToOne Badge badge;
}
`;

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-inverse-one-to-one-'));
mkdirSync(path.join(root, 'src/demo'), { recursive: true });
writeFileSync(path.join(root, 'src/demo/Tenant.java'), TENANT);
afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function finding(
  line: number,
  rule = 'JpaLazyFetching',
  file = 'src/demo/Tenant.java',
): JavaFinding {
  return { tool: 'pmd', rule, path: file, message: 'original', location: { line } };
}

function messageAt(line: number, rule?: string, file?: string): string | undefined {
  return withInverseOneToOneAdvice([finding(line, rule, file)], { projectRoot: root })[0]?.message;
}

describe('withInverseOneToOneAdvice', () => {
  it.each([
    ['a mappedBy one-to-one', 5],
    ['a mappedBy one-to-one whose arguments span lines', 7],
  ])('gives %s the inverse-side advice', (_name, line) => {
    expect(messageAt(line)).toBe(INVERSE_ONE_TO_ONE_ADVICE);
  });

  it.each([
    ['an owning one-to-one', 10],
    ['a many-to-one', 13],
    ['a one-to-one after a commented-out mappedBy', 16],
  ])('keeps the rule message on %s', (_name, line) => {
    expect(messageAt(line)).toBe('original');
  });

  it('leaves other rules and missing files alone', () => {
    expect(messageAt(5, 'JpaVersion')).toBe('original');
    expect(messageAt(5, 'JpaLazyFetching', 'src/demo/Missing.java')).toBe('original');
  });

  it('reads line 1 when a finding has no location', () => {
    const bare: JavaFinding = {
      tool: 'pmd',
      rule: 'JpaLazyFetching',
      path: 'src/demo/Tenant.java',
    };
    expect(withInverseOneToOneAdvice([bare], { projectRoot: root })).toEqual([bare]);
  });
});
