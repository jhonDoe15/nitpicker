import type { FixFile, FixSettings, FixStep } from '../../../../core/fix/typed/fix-types.mts';
import type { Bytes } from '../../../../core/fix/typed/command-types.mts';
import { fixerError } from '../../../../core/fix/tool-steps/commands/fix-command.mts';
import { formatNotes } from '../../../../core/fix/tool-steps/fix-notes.mts';
import { readBytes } from '../../../../core/fix/tool-steps/fix-files.mts';
import { withFixedLineEndingsOf } from '../../../../core/fix/tool-steps/rewrite/line-endings.mts';
import { writeTexts } from '../../../../core/fix/engine/write-texts.mts';
import type { Layout } from '../typed/fix-views.mts';
import { planCodeFixes } from './plan-code-fixes.mts';

type CodeFixSettings = Pick<FixSettings, 'projectRoot' | 'selectedRules' | 'writer'> & {
  readonly layout: Layout;
};
type Planned = ReturnType<typeof planCodeFixes>;

const TOOL = 'typescript code fixes';

function plan(settings: CodeFixSettings, before: Bytes): Planned {
  const sources = [...before].map(([name, bytes]) => ({ name, text: bytes.toString('utf8') }));
  return planCodeFixes({
    projectRoot: settings.projectRoot,
    javascript: settings.layout.javascript,
    files: sources,
    selectedRules: settings.selectedRules,
  });
}

function writePlanned(settings: CodeFixSettings, before: Bytes, planned: Planned) {
  const items = [...before]
    .flatMap(([name, bytes]) => {
      const fixed = planned.texts.get(name);
      return fixed === undefined ? [] : [{ name, bytes, original: bytes.toString('utf8'), fixed }];
    })
    .map(({ name, bytes, original, fixed }) => ({
      name,
      bytes,
      original,
      text: withFixedLineEndingsOf(original, fixed),
    }))
    .filter(({ original, text }) => text !== original);
  return writeTexts(settings.writer, items, TOOL);
}

export function codeFixStep(settings: CodeFixSettings, files: readonly FixFile[]): FixStep {
  if (files.length === 0) {
    return { toolErrors: [], notes: [], fixedFindings: [] };
  }
  const before = readBytes(settings.projectRoot, files);
  try {
    const planned = plan(settings, before);
    const { written, changedMeanwhile, unwritable } = writePlanned(settings, before, planned);
    const kept = new Set(written);
    return {
      toolErrors: [],
      fixedFindings: planned.applied
        .filter(({ name }) => kept.has(name))
        .map(({ name, rule, line }) => `${name}:${String(line)} ${rule} (typescript-code-fix)`),
      notes: formatNotes(TOOL, {
        rewritten: written,
        changedMeanwhile,
        unwritable,
        unformattable: [],
        keptAsIs: [],
      }),
    };
  } catch (error) {
    return { toolErrors: [fixerError('typescript-code-fix', error)], notes: [], fixedFindings: [] };
  }
}
