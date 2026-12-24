import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { applySkillSection, applySnippetSections } from '../core/skills/fix-loop.mts';
import { SLOTS } from '../core/skills/fix-loop-slots.mts';
import { applyGeneratedBlock, applyJscpdMode } from '../shared/reference/build/checks-catalog.mts';
import { applyExamples } from './docs-examples/render.mts';
import { applyActionReference } from './action-inputs.mts';
import { applySupportMatrix } from './platforms/support-matrix.mts';
import { whenInvoked } from '../shared/entry/when-invoked.mjs';

const repositoryRoot = path.resolve(import.meta.dirname, '..');
export const GENERATED_FILES = [
  { file: path.join(repositoryRoot, 'spec/checks.md'), generate: applyGeneratedBlock },
  {
    file: path.join(repositoryRoot, 'languages/typescript/preset/defaults/jscpd.json'),
    generate: applyJscpdMode,
  },
  { file: path.join(repositoryRoot, 'docs/ci.md'), generate: applyActionReference },
  { file: path.join(repositoryRoot, 'docs/compatibility.md'), generate: applySupportMatrix },
  { file: path.join(repositoryRoot, 'README.md'), generate: applyExamples },
  { file: path.join(repositoryRoot, 'docs/examples.md'), generate: applyExamples },
  { file: path.join(repositoryRoot, 'docs/agents-snippet.md'), generate: applySnippetSections },
  ...SLOTS.map(({ preset }) => ({
    file: path.join(repositoryRoot, `skills/nitpicker-${preset}/SKILL.md`),
    generate: applySkillSection(preset),
  })),
];

type GeneratedFile = {
  readonly file: string;
  readonly generate: (text: string) => string;
};

export function staleFiles(files: readonly GeneratedFile[] = GENERATED_FILES): string[] {
  return files
    .filter(
      ({ file, generate }) => generate(readFileSync(file, 'utf8')) !== readFileSync(file, 'utf8'),
    )
    .map(({ file }) => file);
}

export function generateChecks(
  args: readonly string[],
  files: readonly GeneratedFile[],
  stderr: { write(text: string): unknown },
): number {
  if (!args.includes('--check')) {
    for (const { file, generate } of files) {
      writeFileSync(file, generate(readFileSync(file, 'utf8')));
    }
    return 0;
  }
  const stale = staleFiles(files);
  if (stale.length === 0) {
    return 0;
  }
  stderr.write(`Stale (run npm run gen:checks): ${stale.join(', ')}\n`);
  return 1;
}

whenInvoked(import.meta.url, (args) => {
  process.exitCode = generateChecks(args, GENERATED_FILES, process.stderr);
});
