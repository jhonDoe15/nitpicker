import { readdirSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { TROUBLESHOOTING_FILE, troubleshootingUrl } from '../troubleshooting.mts';
import {
  anchorsLinkedFrom,
  files,
  pageEntries,
  read,
  root,
} from '../test-support/troubleshooting-page.mts';
import { byText } from '../../text-order/by-text.mts';

const EVERY_PRESET = [
  'exit-code-2-and-tool-errors',
  'no-merge-base',
  'tests-fail',
  'tests-fail-on-the-base',
  'another-run-is-in-progress',
];
const SECTION_LINK = /\]\(\.\.\/troubleshooting\.md#([a-z0-9-]+)\)/gu;
const PROJECT_TOOL_CONFIG = 'a-project-tool-config-is-missing-or-broken';
const ENGINE_NOTICE = 'a-step-did-not-run-because-the-engine-is-off-missing-or-failed';
const WINDOWS = 'windows-and-wsl';
type PresetGuide = {
  readonly guide: string;
  readonly sections: readonly string[];
  readonly without?: readonly string[];
  readonly others: readonly string[];
};
const PRESET_GUIDES: readonly PresetGuide[] = [
  {
    guide: 'docs/java-preset.md',
    sections: ['Java and Kotlin'],
    others: [PROJECT_TOOL_CONFIG],
  },
  {
    guide: 'docs/kotlin-preset.md',
    sections: ['Java and Kotlin'],
    without: [
      'the-maven-build-fails',
      'error-prone-cannot-find-a-jdk',
      'a-step-did-not-run-because-the-engine-is-off-missing-or-failed',
      'design-facts-cannot-find-a-jdk-21',
    ],
    others: [PROJECT_TOOL_CONFIG],
  },
  { guide: 'docs/python-preset.md', sections: ['Python'], others: [PROJECT_TOOL_CONFIG, WINDOWS] },
  { guide: 'docs/go-preset.md', sections: ['Go'], others: [] },
  {
    guide: 'docs/typescript-strict-preset.md',
    sections: ['TypeScript and JavaScript', 'Tests'],
    others: [PROJECT_TOOL_CONFIG, WINDOWS, ENGINE_NOTICE],
  },
];
const entries = pageEntries();
const entrySlugs = entries.map(({ slug }) => slug);

function expectedIndex({ sections, without = [], others }: PresetGuide): string[] {
  const inSections = entries
    .filter(({ section }) => sections.includes(section))
    .map(({ slug }) => slug)
    .filter((slug) => !without.includes(slug));
  return [...new Set([...inSections, ...others, ...EVERY_PRESET])].toSorted(byText);
}

describe('the links to the page from the documentation', () => {
  const documents = [
    'README.md',
    'CHANGELOG.md',
    ...files('docs', (name: string) => name.endsWith('.md')),
    ...files('skills', (name: string) => name.endsWith('.md')),
  ];

  it('point at headings that exist', () => {
    const linked = anchorsLinkedFrom(documents);

    expect(linked.length).toBeGreaterThan(20);
    expect(linked.filter(({ anchor }) => !entrySlugs.includes(anchor))).toEqual([]);
  });

  it('is linked from the README, the usage guide, the agent snippet and the changelog', () => {
    const unlinked = [
      'README.md',
      'docs/usage.md',
      'docs/agents-snippet.md',
      'CHANGELOG.md',
    ].filter((file) => !read(file).includes(path.basename(TROUBLESHOOTING_FILE)));

    expect(unlinked).toEqual([]);
  });

  it('is linked by its full URL from every skill', () => {
    const pageUrl = troubleshootingUrl(undefined);
    const unlinked = readdirSync(path.join(root, 'skills')).filter(
      (skill) => !read(`skills/${skill}/SKILL.md`).includes(`(${String(pageUrl)})`),
    );

    expect(unlinked).toEqual([]);
  });
});

describe('the troubleshooting section of each preset guide', () => {
  it.each(PRESET_GUIDES)('lists the entries $guide meets, and only those', (preset) => {
    const section = read(preset.guide.replace(/\.md$/u, '/troubleshooting.md'));
    const listed = [
      ...new Set([...section.matchAll(SECTION_LINK)].map(([, anchor = '']) => anchor)),
    ];

    expect(listed.toSorted(byText)).toEqual(expectedIndex(preset));
  });

  it('is where the usage guide sends each preset, instead of a list of its own', () => {
    const usage = read('docs/usage.md');
    const sent = [...usage.matchAll(/^Troubleshooting: [^\n]*\n\[[^\]]+\]\(([^)]+)\)/gmu)].map(
      ([, target = '']) => target,
    );

    expect([...new Set(sent)].toSorted(byText)).toEqual(
      PRESET_GUIDES.map(({ guide }) =>
        path.join(path.basename(guide, '.md'), 'troubleshooting.md'),
      ).toSorted(byText),
    );
  });
});
