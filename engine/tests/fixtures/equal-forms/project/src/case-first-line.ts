declare function read(path: string): string;
declare function readLater(path: string): Promise<string>;
declare function errorMessage(error: unknown): string;
declare const os: { EOL: string };
declare const EOL: string;
type Commit = { message: string; body: string; title?: string };
class Blocks {
  split(separator: string, limit?: number): string[] {
    return [separator, String(limit)];
  }
}
const LINE_BREAK = /\r?\n/;
const COMMA = ',';
const HELP = 'usage\nmore';

export const reportsParameter = (output: string) => output.split('\n')[0];
export const reportsAsserted = (output: string) => output.split('\n')[0]!.trim();
export const reportsAt = (output: string) => output.split('\n').at(0);
export const reportsShift = (output: string) => output.split('\n').shift();
export const reportsOptionalText = (output?: string) => output?.split('\n')[0];
export const reportsOptionalPart = (output: string) => output.split('\n')?.[0];
export const reportsBothOptional = (output?: string) => output?.split('\n')?.at(0);
export const reportsRegularExpression = (output: string) => output.split(/\r?\n/)[0];
export const reportsBlankLine = (raw: string) => raw.split(/\r?\n\r?\n/)[0];
export const reportsNamedSeparator = (raw: string) => raw.split(LINE_BREAK)[0];
export const reportsEndOfLine = (raw: string) => raw.split(os.EOL)[0];
export const reportsImportedEndOfLine = (raw: string) => raw.split(EOL)[0];
export const reportsFile = (path: string) => read(path).split('\n')[0];
export const reportsAwaitedFile = async (path: string) => (await readLater(path)).split('\n')[0];
export const reportsTrimmed = (raw: string) => raw.trim().split('\n')[0];
export const reportsBody = (commit: Commit) => commit.body.split('\n')[0];
export const reportsFallback = (title: string | undefined, prompt: string) => (title || prompt).split('\n')[0];
export const reportsRestOfText = (raw: string) => raw.slice(4).split('\n')[0];
export const reportsNamedText = (path: string) => {
  const text = read(path);
  return text.split('\n')[0];
};
export const reportsJoined = (lines: string[]) => `${lines.join('\n')}`.split('\n')[0];

export const silentLimit = (output: string) => output.split('\n', 1)[0];
export const silentSecond = (output: string) => output.split('\n')[1];
export const silentLast = (output: string) => output.split('\n').at(-1);
export const silentList = (output: string) => output.split('\n');
export const silentComma = (output: string) => output.split(',')[0];
export const silentNamedComma = (output: string) => output.split(COMMA)[0];
export const silentSpaces = (output: string) => output.split(/\s+/)[0];
export const silentAllButBreaks = (output: string) => output.split(/[^\n]/)[0];
export const silentEscapedBackslash = (output: string) => output.split('\\n')[0];
export const silentUnknownSeparator = (output: string, separator: string) => output.split(separator)[0];
export const silentMessage = (commit: Commit) => commit.message.split('\n')[0];
export const silentStack = (error: Error) => error.stack?.split('\n')[0];
export const silentErrorText = (error: unknown) => String(error).split('\n')[0];
export const silentErrorMethod = (error: Error) => error.toString().split('\n')[0];
export const silentNamedMessage = (commitMessage: string) => commitMessage.trim().split('\n')[0];
export const silentMessageHelper = (error: unknown) => errorMessage(error).split('\n')[0];
export const silentValueOfName = (commit: Commit) => {
  const text = commit.message;
  return text.split('\n')[0];
};
export const silentShortSides = (commit: Commit) => (commit.title ?? commit.message).split('\n')[0];
export const silentCut = (output: string) => output.slice(0, 200).split('\n')[0];
export const silentWritten = () => HELP.split('\n')[0];
export const silentOwnSplit = (blocks: Blocks) => blocks.split('\n')[0];
export const silentAny = (text: any) => text.split('\n')[0];
