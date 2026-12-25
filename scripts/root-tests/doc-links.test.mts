import { existsSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { files, read, root } from '../../shared/messages/test-support/troubleshooting-page.mts';
import { headingAnchors } from '../../shared/reference/build/guide-pages.mts';

const FENCED = /^\s*```[\s\S]*?^\s*```/gmu;
const CODE = /`[^`\n]*`/gu;
const RELATIVE_LINK = /\]\((?!\w+:)([^)\s]+)\)/gu;
const NAMED_ANCHOR = /<a id="([^"]+)">/gu;
const GENERATED = 'docs/rules/';

function isPage(name: string): boolean {
  return name.endsWith('.md');
}

function anchorsOf(text: string): string[] {
  return [...headingAnchors(text), ...[...text.matchAll(NAMED_ANCHOR)].map(([, id = '']) => id)];
}

function isDead(page: string, link: string): boolean {
  const [target = '', anchor] = link.split('#');
  const file = target === '' ? page : path.posix.join(path.posix.dirname(page), target);
  if (!existsSync(path.join(root, file))) {
    return true;
  }
  return anchor !== undefined && isPage(file) && !anchorsOf(read(file)).includes(anchor);
}

function deadLinks(page: string, text: string): string[] {
  const prose = text.replaceAll(FENCED, '').replaceAll(CODE, '');
  return [...prose.matchAll(RELATIVE_LINK)]
    .map(([, link = '']) => link)
    .filter((link) => isDead(page, link))
    .map((link) => `${page}: ${link}`);
}

describe('the links between the documentation pages', () => {
  const pages = [
    ...readdirSync(root).filter(isPage),
    ...['docs', 'spec', 'skills'].flatMap((folder) => files(folder, isPage)),
  ].filter((page) => !page.startsWith(GENERATED));

  it('point at files and headings that exist', () => {
    expect(pages.length).toBeGreaterThan(100);
    expect(pages.flatMap((page) => deadLinks(page, read(page)))).toEqual([]);
  });

  it('are reported when the file or the heading is missing', () => {
    const text = '[a](usage.md) [b](gone.md) [c](usage.md#gone) [d](#gone) `[e](gone.md)`';
    expect(deadLinks('docs/java-preset.md', text)).toEqual([
      'docs/java-preset.md: gone.md',
      'docs/java-preset.md: usage.md#gone',
      'docs/java-preset.md: #gone',
    ]);
  });
});
