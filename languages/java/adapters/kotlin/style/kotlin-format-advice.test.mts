import { describe, expect, it } from 'vitest';
import {
  kotlinFormatAdvice as untypedKotlinFormatAdvice,
  kotlinSummary as untypedKotlinSummary,
} from './kotlin-format-advice.mts';

type SummaryTools = {
  formatter?: string;
  ktfmtStyle?: string;
  ktfmtEditorconfig?: true;
  editorconfigIgnored?: true;
  editorconfigFiles?: string[];
  detektIgnored?: string;
};

type FlaggedTools = Omit<SummaryTools, 'ktfmtEditorconfig' | 'editorconfigIgnored'> & {
  ktfmtEditorconfig: boolean;
  editorconfigIgnored: boolean;
};

function withFlags(tools: SummaryTools): FlaggedTools {
  return {
    ...tools,
    ktfmtEditorconfig: tools.ktfmtEditorconfig === true,
    editorconfigIgnored: tools.editorconfigIgnored === true,
  };
}

function kotlinFormatAdvice(tools: SummaryTools): ReturnType<typeof untypedKotlinFormatAdvice> {
  return untypedKotlinFormatAdvice(withFlags(tools));
}

function kotlinSummary(tools: SummaryTools, conventions: Record<string, string>): string[] {
  return untypedKotlinSummary(withFlags(tools), conventions);
}

const OPT_IN = (tool: string) =>
  `"tools": { "${tool}": { "precedence": ["project", "nitpicker"] } }`;

describe('the advice on the findings', () => {
  it('sends a ktfmt finding to nitpicker --fix', () => {
    expect(kotlinFormatAdvice({}).ktfmt).toBe(
      'Run `nitpicker --fix` to format the changed files; it skips a file that was already unformatted on the base, so format such lines by hand.',
    );
  });

  it('names the switch of a ktlint rule and when nitpicker reads the .editorconfig', () => {
    expect(kotlinFormatAdvice({}).ktlint('ktlint_standard_indent')).toBe(
      'Run nitpicker --fix to apply the fixes ktlint has, or lift this rule with ktlint_standard_indent = disabled in .editorconfig, which nitpicker reads only when ktlint lists "project" (see the start of the run).',
    );
  });

  it('names the detekt config that was left out, and has no advice without one', () => {
    expect(kotlinFormatAdvice({ detektIgnored: 'config/detekt/detekt.yml' }).detekt).toBe(
      'Nitpicker runs detekt without your config/detekt/detekt.yml (see the start of the run).',
    );
    expect(kotlinFormatAdvice({}).detekt).toBeUndefined();
  });
});

describe('the summary lines of the run', () => {
  it('prints the ktfmt command with every flag, once', () => {
    expect(kotlinSummary({ formatter: 'ktfmt', ktfmtStyle: 'kotlinlang' }, {})).toEqual([
      'Format with ktfmt: ktfmt --kotlinlang-style <Kotlin files>',
    ]);
    expect(
      kotlinSummary({ formatter: 'ktfmt', ktfmtStyle: 'google', ktfmtEditorconfig: true }, {}),
    ).toEqual(['Format with ktfmt: ktfmt --google-style --enable-editorconfig <Kotlin files>']);
  });

  it('says that ktfmt ignores the .editorconfig only when the project has one', () => {
    const tools = { formatter: 'ktfmt', ktfmtStyle: 'meta' };

    expect(kotlinSummary({ ...tools, editorconfigIgnored: true }, {})[1]).toBe(
      `Ignoring .editorconfig; opt in with ${OPT_IN('ktfmt')}`,
    );
  });

  it('names the settings ktlint runs with, and the .editorconfig it ignores if there is one', () => {
    const conventions = { 'kotlin.indentation': '2', 'kotlin.trailingCommas': 'never' };

    expect(kotlinSummary({ formatter: 'ktlint' }, conventions)).toEqual([
      'ktlint runs with indent_size = 2, ij_kotlin_allow_trailing_comma = false, ij_kotlin_allow_trailing_comma_on_call_site = false',
    ]);
    expect(kotlinSummary({ formatter: 'ktlint' }, {})).toEqual([
      "ktlint runs with ktlint's defaults",
    ]);
    expect(kotlinSummary({ formatter: 'ktlint', editorconfigIgnored: true }, {})).toEqual([
      "ktlint runs with ktlint's defaults",
      `Ignoring .editorconfig; opt in with ${OPT_IN('ktlint')}`,
    ]);
  });

  it('says ktlint reads the .editorconfig files once the project is listed', () => {
    expect(
      kotlinSummary(
        { formatter: 'ktlint', editorconfigFiles: ['/p/.editorconfig'] },
        {
          'kotlin.indentation': '2',
        },
      ),
    ).toEqual([
      'ktlint reads your .editorconfig files, and uses indent_size = 2 where they set nothing; the followed limits (indent_size) win over them',
    ]);
  });

  it('says nothing about followed limits when the project follows none', () => {
    expect(
      kotlinSummary({ formatter: 'ktlint', editorconfigFiles: ['/p/.editorconfig'] }, {}),
    ).toEqual([
      "ktlint reads your .editorconfig files, and uses ktlint's defaults where they set nothing",
    ]);
  });

  it('names the detekt config that is left out, and nothing when it is used or absent', () => {
    expect(kotlinSummary({ formatter: 'none', detektIgnored: 'detekt.yml' }, {})).toEqual([
      `Ignoring detekt.yml; opt in with ${OPT_IN('detekt')}`,
    ]);
    expect(kotlinSummary({ formatter: 'none' }, {})).toEqual([]);
  });
});
