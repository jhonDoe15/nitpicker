type Pinned = Readonly<Record<string, string>>;
export type JavaFormatter = {
  readonly tool: string;
  readonly label: string;
  readonly classpath: string;
  readonly mainClass: string;
  readonly flags: readonly string[];
  readonly pin: string;
  readonly coordinates: (pinned: Pinned, version?: string) => string;
};
type KotlinFormatter = {
  readonly label: string;
  readonly mainClass: string;
  readonly coordinates: (pinned: Pinned) => string;
};
type FormatterSettings = {
  readonly version?: string | undefined;
  readonly options?: readonly string[];
};

const GOOGLE_FORMAT = {
  tool: 'google-java-format',
  classpath: 'format',
  mainClass: 'com.google.googlejavaformat.java.Main',
  pin: 'googleJavaFormat',
  coordinates: (pinned: Pinned, version: string = String(pinned['googleJavaFormat'])) =>
    `com.google.googlejavaformat:google-java-format:${version}`,
};

export const JAVA_FORMATTERS: Readonly<Record<string, JavaFormatter>> & {
  readonly google: JavaFormatter;
  readonly aosp: JavaFormatter;
  readonly palantir: JavaFormatter;
} = {
  google: { ...GOOGLE_FORMAT, label: 'google-java-format', flags: [] },
  aosp: { ...GOOGLE_FORMAT, label: 'google-java-format --aosp', flags: ['--aosp'] },
  palantir: {
    tool: 'palantir-java-format',
    label: 'palantir-java-format',
    classpath: 'format-palantir',
    mainClass: 'com.palantir.javaformat.java.Main',
    flags: ['--palantir'],
    pin: 'palantirJavaFormat',
    coordinates: (pinned: Pinned, version: string = String(pinned['palantirJavaFormat'])) =>
      `com.palantir.javaformat:palantir-java-format:${version}`,
  },
};

/** The version of the style's formatter that runs: the project's own, or the one nitpicker pins. */
export function formatterVersion(
  style: string | undefined,
  pinned: Pinned,
  version: string | undefined,
): string | undefined {
  const formatter = JAVA_FORMATTERS[style ?? 'google'];
  return formatter === undefined ? undefined : (version ?? pinned[formatter.pin]);
}

const SKIP_FLAGS: Readonly<Record<string, string>> = {
  skipJavadocFormatting: '--skip-javadoc-formatting',
  skipReflowingLongStrings: '--skip-reflowing-long-strings',
};
const GOOGLE_SKIP_FLAGS_FROM: readonly [number, number] = [1, 8];

function atLeast(version: string, [major, minor]: readonly [number, number]): boolean {
  const [first = 0, second = 0] = version.split('.').map(Number);
  return first > major || (first === major && second >= minor);
}

export function formatterOptionFlags(
  style: string,
  { version, options = [] }: FormatterSettings = {},
): string[] {
  const google = style !== 'palantir';
  if (google && version !== undefined && !atLeast(version, GOOGLE_SKIP_FLAGS_FROM)) {
    return [];
  }
  return options.flatMap((option) => {
    const flag = SKIP_FLAGS[option];
    return flag !== undefined && (google || option === 'skipReflowingLongStrings') ? [flag] : [];
  });
}

export const KOTLIN_FORMATTERS: Readonly<Record<string, KotlinFormatter>> = {
  ktlint: {
    label: 'ktlint',
    mainClass: 'com.pinterest.ktlint.Main',
    coordinates: (pinned) => `com.pinterest.ktlint:ktlint-cli:${String(pinned['ktlint'])}:all`,
  },
  ktfmt: {
    label: 'ktfmt',
    mainClass: 'com.facebook.ktfmt.cli.Main',
    coordinates: (pinned) => `com.facebook:ktfmt:${String(pinned['ktfmt'])}:with-dependencies`,
  },
};
