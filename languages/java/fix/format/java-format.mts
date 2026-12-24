import path from 'node:path';
import { containedPath } from '../../../../core/fix/tool-steps/paths/contained-path.mts';
import { failureOf } from '../tools/failure-of.mts';
import { JAVA_FORMATTERS } from '../../adapters/style/jvm-formatters.mts';
import { JAVAC_EXPORTS } from '../../maven/maven-lint.mts';
import { callUntyped } from '../../adapters/typed/java-values.mts';
import { fieldOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import {
  type FormatterPlan,
  readWorkspaceFile,
  runFormatterJar,
  withWorkspace,
  writeWorkspaceFile,
} from './formatter-run.mts';

type JavaFormatRequest = {
  readonly style: string;
  readonly flags?: readonly string[];
  readonly classpath: unknown;
  readonly java: unknown;
  readonly executeFixCommand: unknown;
};
type Formatted = {
  readonly formatted: Map<string, string>;
  readonly unformattable: string[];
};

const OPERATION = 'java-format-fix';
const javacExports: readonly string[] = JAVAC_EXPORTS;

function formatterOf(style: string): unknown {
  return fieldOf(JAVA_FORMATTERS, style);
}

export function javaFormatterPlan(
  style: string,
  pinned: unknown,
  version: unknown,
): FormatterPlan | undefined {
  const formatter = formatterOf(style);
  return formatter === undefined
    ? undefined
    : {
        label: textOf(fieldOf(formatter, 'label')),
        operation: OPERATION,
        tools: {
          'java-format': {
            coordinates: textOf(callUntyped(fieldOf(formatter, 'coordinates'), pinned, version)),
            transitive: true,
          },
        },
      };
}

function writtenEntries(
  directory: string,
  sources: ReadonlyMap<string, string | Uint8Array>,
): { readonly name: string; readonly relative: string }[] {
  const entries = [...sources].map(([name, content], index) => ({
    name,
    content,
    relative: `${String(index)}/${path.posix.basename(name)}`,
  }));
  for (const { relative, content } of entries) {
    writeWorkspaceFile(directory, relative, content);
  }
  return entries.map(({ name, relative }) => ({ name, relative }));
}

export function javaFormat({
  style,
  flags: optionFlags = [],
  classpath,
  java,
  executeFixCommand,
}: JavaFormatRequest): (sources: ReadonlyMap<string, string | Uint8Array>) => Formatted {
  const formatter = formatterOf(style);
  const label = textOf(fieldOf(formatter, 'label'));
  const mainClass = textOf(fieldOf(formatter, 'mainClass'));
  const flags = textsOf(fieldOf(formatter, 'flags'));
  return function format(sources) {
    return withWorkspace((directory) => {
      const entries = writtenEntries(directory, sources);
      const result = runFormatterJar({
        operation: OPERATION,
        tool: label,
        java,
        classpath,
        mainClass,
        jvmArgs: javacExports,
        args: [
          ...flags,
          ...optionFlags,
          '--replace',
          ...entries.map(({ relative }): string => containedPath(directory, relative)),
        ],
        cwd: directory,
        acceptedStatuses: [0, 1],
        executeFixCommand,
      });
      const stderr = textOf(fieldOf(result, 'stderr'));
      const unformattable = entries
        .filter(({ relative }) => stderr.includes(`${textOf(containedPath(directory, relative))}:`))
        .map(({ name }) => name);
      if (fieldOf(result, 'status') !== 0 && unformattable.length === 0) {
        throw new Error(`${label} failed: ${failureOf(result)}`);
      }
      return {
        formatted: new Map(
          entries.map(({ name, relative }) => [name, readWorkspaceFile(directory, relative)]),
        ),
        unformattable,
      };
    });
  };
}

const LINE_BREAK = /\r\n?/gu;

function sourceText(text: string | Uint8Array): string {
  return typeof text === 'string' ? text : Buffer.from(text).toString('utf8');
}

function sameText(formatted: string | undefined, source: string | Uint8Array): boolean {
  return (
    formatted?.replaceAll(LINE_BREAK, '\n') === sourceText(source).replaceAll(LINE_BREAK, '\n')
  );
}

type SourceFormat = (sources: ReadonlyMap<string, string | Uint8Array>) => Formatted;

/**
 * A Java format for a formatter that only the files' vote chose: when it would change more than half of the
 * files, the code does not follow it, so nothing is rewritten and `notes` says why.
 */
export function unlessRefuted(
  format: SourceFormat,
  label: string,
): { readonly format: SourceFormat; readonly notes: () => readonly string[] } {
  const notes: string[] = [];
  function checked(sources: ReadonlyMap<string, string | Uint8Array>): Formatted {
    const result = format(sources);
    const changed = [...sources].filter(
      ([name, text]) =>
        !(result.unformattable.includes(name) || sameText(result.formatted.get(name), text)),
    ).length;
    if (changed * 2 <= sources.size) {
      return result;
    }
    notes.push(
      `${label} was chosen from the files' layout, not from the build, but would change ${String(changed)} of ${String(sources.size)} Java files, so the project does not follow it and Java files were not rewritten: pin "conventions.java.formatter" to format them anyway`,
    );
    return {
      formatted: new Map([...sources].map(([name, text]) => [name, sourceText(text)])),
      unformattable: [],
    };
  }
  return { format: checked, notes: () => [...notes] };
}
