import { describe, expect, it } from 'vitest';
import { listingText, type Listing } from './projects-listing.mts';

function listing(source: string, outside: readonly string[] = []): Listing {
  return {
    source,
    selectedBy: '--all',
    projects: [{ path: 'web', preset: 'typescript', origin: 'x', selected: false, reason: 'r' }],
    outside,
  };
}

const ROW = '  skip web (typescript; x): r\n';

describe('the text listing of the projects', () => {
  it('says where the projects come from', () => {
    expect(
      ['declared', 'detected', 'paired'].map((source) => listingText(listing(source))),
    ).toEqual([
      `1 project listed in "projects" of nitpicker.config.json, 0 selected by --all:\n${ROW}`,
      `1 project detected, 0 selected by --all:\n${ROW}`,
      `1 project, 0 selected by --all:\n${ROW}`,
    ]);
  });

  it('names the changed files outside every project, at most five', () => {
    const five = ['a', 'b', 'c', 'd', 'e'];
    const header = `1 project, 0 selected by --all:\n${ROW}`;
    const outside = 'Changed files outside every project, not checked: a, b, c, d, e';

    expect([five, [...five, 'f', 'g']].map((files) => listingText(listing('x', files)))).toEqual([
      `${header}${outside}\n`,
      `${header}${outside} and 2 more\n`,
    ]);
  });
});
