import type { PinnedTools } from '../../../catalog/java-build.mts';
type KotlinTool = {
  readonly name: string;
  readonly coordinates: string[];
  readonly exclusions?: string[];
};

const FAT_JAR = ['*'];

const KOTLIN_COMPILER_TOOL = 'kotlin-compiler';
const DETEKT_TOOL = 'detekt';
const DETEKT_STDLIB_TOOL = 'detekt-stdlib';

const FORMATTER_TOOLS: Readonly<Record<string, ((pinned: PinnedTools) => KotlinTool) | undefined>> =
  {
    ktlint: (pinned: PinnedTools): KotlinTool => ({
      name: 'ktlint',
      coordinates: [`com.pinterest.ktlint:ktlint-cli:${String(pinned['ktlint'])}:all`],
      exclusions: FAT_JAR,
    }),
    ktfmt: (pinned: PinnedTools): KotlinTool => ({
      name: 'ktfmt',
      coordinates: [`com.facebook:ktfmt:${String(pinned['ktfmt'])}:with-dependencies`],
      exclusions: FAT_JAR,
    }),
  };

export function kotlinTools(pinned: PinnedTools, formatter: string): KotlinTool[] {
  const formatterTool = FORMATTER_TOOLS[formatter];
  return [
    {
      name: KOTLIN_COMPILER_TOOL,
      coordinates: [
        `org.jetbrains.kotlin:kotlin-compiler-embeddable:${String(pinned['kotlinCompiler'])}`,
      ],
    },
    {
      name: DETEKT_TOOL,
      coordinates: [`io.gitlab.arturbosch.detekt:detekt-cli:${String(pinned['detekt'])}:all`],
      exclusions: FAT_JAR,
    },
    {
      name: DETEKT_STDLIB_TOOL,
      coordinates: [`org.jetbrains.kotlin:kotlin-stdlib:${String(pinned['detektKotlin'])}`],
      exclusions: FAT_JAR,
    },
    ...(formatterTool === undefined ? [] : [formatterTool(pinned)]),
  ];
}
