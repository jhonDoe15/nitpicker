import { type EslintFinding, type EslintMessage, isFieldRecord } from '../typed/engine.mts';

export const UNPARSED_FILE = 'unparsed-file';

function positionOf(value: unknown): number {
  return typeof value === 'number' && Number.isInteger(value) && value > 0 ? value : 1;
}

const PROJECT_SETUP =
  /parserOptions|project service|tsconfig|not included in|allowDefaultProject/iu;

export function isFatal(message: unknown): message is EslintMessage {
  return isFieldRecord(message) && message.fatal === true;
}

function fatalMessageOf(messages: readonly unknown[], context: string): EslintMessage | undefined {
  const fatal = messages.find(isFatal);
  const text = fatal?.message;
  if (typeof text === 'string' && PROJECT_SETUP.test(text)) {
    throw new Error(`${context} is fatal: ${text}`);
  }
  return fatal;
}

function unparsedFileNote({
  message,
  relativePath,
  analyzerName,
}: {
  readonly message: EslintMessage;
  readonly relativePath: string;
  readonly analyzerName: string;
}): EslintFinding {
  const reason = typeof message.message === 'string' ? message.message : 'parse failed';
  return {
    tool: analyzerName,
    rule: UNPARSED_FILE,
    path: relativePath,
    identity: UNPARSED_FILE,
    message: [
      `${analyzerName} could not parse ${relativePath} (${reason}),`,
      'so it did not lint this file; the other files were linted.',
    ].join(' '),
    location: { line: positionOf(message.line), column: positionOf(message.column) },
    classification: 'descriptive',
  };
}

export function unparsedNotes({
  messages,
  context,
  relativePath,
  analyzerName,
}: {
  readonly messages: readonly unknown[];
  readonly context: string;
  readonly relativePath: string;
  readonly analyzerName: string;
}): { readonly finding: EslintFinding; readonly plan: undefined }[] {
  const fatal = fatalMessageOf(messages, context);
  return fatal === undefined
    ? []
    : [
        {
          finding: unparsedFileNote({ message: fatal, relativePath, analyzerName }),
          plan: undefined,
        },
      ];
}
