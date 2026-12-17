import type { Declared } from './build-style/java-formatter-detection.mts';
import { SKIP_JAVADOC, SKIP_REFLOW } from './build-style/java-formatter-options.mts';
import { JAVA_FORMATTER } from '../catalog/conventions/java-conventions.mts';

export type Current = { current?: Declared | undefined; voted?: string | undefined };

function javadocNote({ formatter, options }: { formatter: string; options: string[] }): string {
  if (options.includes(SKIP_JAVADOC)) {
    return 'Javadoc left as written';
  }
  return formatter === 'palantir'
    ? 'Javadoc formatting (formatJavadoc) is not checked: the palantir-java-format command line cannot format it'
    : 'Javadoc formatted';
}

export function formatterNote(
  id: string,
  { current: declared, voted }: Current,
): string | undefined {
  if (id !== JAVA_FORMATTER || declared === undefined) {
    return id === JAVA_FORMATTER ? voted : undefined;
  }
  const { version, options } = declared;
  const parts = [
    ...(version === undefined ? [] : [`version ${version}`]),
    ...(options === undefined
      ? []
      : [
          javadocNote({ formatter: declared.formatter, options }),
          options.includes(SKIP_REFLOW) ? 'long strings not reflowed' : 'long strings reflowed',
        ]),
  ];
  return parts.length === 0 ? undefined : parts.join(', ');
}
