import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { readSpringDocuments } from '../../spring/spring-config-files.mts';
import { relaxKey } from '../../spring/spring-config-parser.mts';

type SpringDocuments = (
  projectRoot: string,
  roots: readonly string[],
) => readonly {
  readonly fileProfile: string | undefined;
  readonly profiles: readonly string[];
  readonly entries: readonly { readonly key: string; readonly value: string }[];
}[];

const documentsOf: SpringDocuments = readSpringDocuments;
const LOG_CONFIG = /^(?:logback|log4j2)[\w.-]*\.(?:xml|json|ya?ml|properties)$/u;
const JSON_ENCODERS = [
  'LogstashEncoder',
  'LoggingEventCompositeJsonEncoder',
  'LogstashLayout',
  'EcsEncoder',
  'JsonTemplateLayout',
  'JsonLayout',
  'EcsLayout',
  'GelfLayout',
  'JsonEncoder',
];
const XML_COMMENT = /<!--[\s\S]*?-->/gu;
const PLAIN_TEXT = /\bPatternLayout(?:Encoder)?\b|<encoder\s*>|<PatternLayout\b/u;
const STRUCTURED_CONSOLE = relaxKey('logging.structured.format.console');

function readText(file: string): string {
  try {
    return readFileSync(file, 'utf8');
  } catch {
    return '';
  }
}

function logConfigFiles(directory: string): string[] {
  try {
    return readdirSync(directory, { withFileTypes: true })
      .filter((entry) => entry.isFile() && LOG_CONFIG.test(entry.name))
      .map((entry) => path.join(directory, entry.name));
  } catch {
    return [];
  }
}

function namesJsonEncoder(text: string): boolean {
  const words = new Set(text.match(/\w+/gu) ?? []);
  return JSON_ENCODERS.some((name) => words.has(name));
}

function writesOnlyJson(file: string): boolean {
  const text = readText(file).replaceAll(XML_COMMENT, '');
  return namesJsonEncoder(text) && !PLAIN_TEXT.test(text);
}

/**
 * Whether the project writes its log events as JSON only: a Logback or Log4j 2 configuration in a resource root
 * names a JSON encoder or layout and no plain-text pattern, or Spring Boot's structured console logging is set
 * outside a profile.
 */
export function logsJson(projectRoot: string, resourceRoots: readonly string[]): boolean {
  const files = resourceRoots.flatMap((root) => logConfigFiles(path.resolve(projectRoot, root)));
  if (files.length > 0) {
    return files.every(writesOnlyJson);
  }
  return documentsOf(projectRoot, resourceRoots).some(
    (document) =>
      document.fileProfile === undefined &&
      document.profiles.length === 0 &&
      document.entries.some(
        (entry) => relaxKey(entry.key) === STRUCTURED_CONSOLE && entry.value.trim() !== '',
      ),
  );
}
