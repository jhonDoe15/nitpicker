import { readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { decodedText } from '../../../../../../shared/source-text/encoding/marked-text.mts';

const EXTENSIONS = ['', '.ts', '.tsx', '.mts', '.cts', '.js', '.mjs', '.jsx'];
const INDEX_FILES = ['index.ts', 'index.tsx', 'index.mts', 'index.js'];
const COMPILED_EXTENSION = /\.(?:[cm]?js|jsx)$/u;
const SOURCE_FOR_COMPILED = ['.ts', '.tsx', '.mts', '.cts'];

function candidates(importer: string, specifier: string): string[] {
  const base = path.resolve(path.dirname(importer), specifier);
  const stem = base.replace(COMPILED_EXTENSION, '');
  return [
    ...EXTENSIONS.map((extension) => `${base}${extension}`),
    ...SOURCE_FOR_COMPILED.map((extension) => `${stem}${extension}`),
    ...INDEX_FILES.map((file) => path.join(base, file)),
  ];
}

export function moduleText(importer: string, specifier: string): string | undefined {
  const found = candidates(importer, specifier).find(
    (file) =>
      path.extname(file) !== '' && statSync(file, { throwIfNoEntry: false })?.isFile() === true,
  );
  return found === undefined ? undefined : decodedText(readFileSync(found));
}

const IDENTIFIER = /[A-Za-z_$][\w$]*/gu;

export function providesLayerFor(text: string, capability: string): boolean {
  const names: readonly string[] = text.match(IDENTIFIER) ?? [];
  return text.includes('Layer.') && names.includes(capability);
}
