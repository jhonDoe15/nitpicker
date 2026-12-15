import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { INVERSE_ONE_TO_ONE_ADVICE, withInverseOneToOneAdvice } from './inverse-one-to-one.mts';
import type { JavaFinding } from '../typed/java-values.mts';

const LODGER = `package menagerie;

@Entity
class Lodger {
  @OneToOne(mappedBy = "lodger", cascade = CascadeType.ALL)
  Gizmos gizmos;
  @OneToOne(cascade = CascadeType.ALL,
      mappedBy = "lodger")
  Bio bio;
  @OneToOne
  @JoinColumn(name = "rung_ref")
  Rung rung;
  @ManyToOne
  Shire shire;
  // @OneToOne(mappedBy = "lodger")
  @OneToOne Rosette rosette;
  @JsonIgnore @OneToOne(mappedBy = "lodger") Owner owner;
  @OneToOne(fetch = FetchType.LAZY, mappedBy = "lodger") Gourd gourd;
  @Schema(example = "https://x.io/gizmos") @OneToOne(mappedBy = "lodger") Fig fig;
  @Schema(example = "/api/*") @OneToOne(mappedBy = "lodger") Plum plum;
  /* closes nothing */
}
`;

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-inverse-one-to-one-'));
mkdirSync(path.join(root, 'src/menagerie'), { recursive: true });
writeFileSync(path.join(root, 'src/menagerie/Lodger.java'), LODGER);
afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function finding(
  line: number,
  rule = 'JpaLazyFetching',
  file = 'src/menagerie/Lodger.java',
  column?: number,
): JavaFinding {
  const location = column === undefined ? { line } : { line, column };
  return { tool: 'pmd', rule, path: file, message: 'original', location };
}

function messageAt(
  line: number,
  rule?: string,
  file?: string,
  column?: number,
): string | undefined {
  return withInverseOneToOneAdvice([finding(line, rule, file, column)], { projectRoot: root })[0]
    ?.message;
}

describe('withInverseOneToOneAdvice', () => {
  it.each([
    ['a mappedBy one-to-one', 5],
    ['a mappedBy one-to-one whose arguments span lines', 7],
    ['a mappedBy one-to-one that already says LAZY', 18],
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

  it('reads from the finding column when another annotation shares the line', () => {
    expect(messageAt(17, undefined, undefined, 15)).toBe(INVERSE_ONE_TO_ONE_ADVICE);
    expect(messageAt(17, undefined, undefined, 3)).toBe('original');
  });

  it('reads string literals with comment markers as strings', () => {
    expect(messageAt(19, undefined, undefined, 44)).toBe(INVERSE_ONE_TO_ONE_ADVICE);
    expect(messageAt(20, undefined, undefined, 31)).toBe(INVERSE_ONE_TO_ONE_ADVICE);
  });

  it('keeps the rule message when the finding line is past the end of the file', () => {
    expect(messageAt(40)).toBe('original');
  });

  it('leaves other rules and missing files alone', () => {
    expect(messageAt(5, 'JpaVersion')).toBe('original');
    expect(messageAt(5, 'JpaLazyFetching', 'src/menagerie/Evaporated.java')).toBe('original');
    expect(messageAt(5, 'JpaLazyFetching', '../outside/Lodger.java')).toBe('original');
  });

  it('reads line 1 when a finding has no location', () => {
    const bare: JavaFinding = {
      tool: 'pmd',
      rule: 'JpaLazyFetching',
      path: 'src/menagerie/Lodger.java',
    };
    expect(withInverseOneToOneAdvice([bare], { projectRoot: root })).toEqual([bare]);
  });
});
