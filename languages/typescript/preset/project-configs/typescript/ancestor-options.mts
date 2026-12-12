import path from 'node:path';
import { fieldsOf, parseJson } from '../../../../../shared/values/readers.mts';
import { parsedTsconfig } from '../../modules/tsconfig-files.mts';
import { nearestAncestorTsconfig } from './ancestor-tsconfig.mts';

const JSX_NAMES: ReadonlyMap<number, string> = new Map([
  [1, 'preserve'],
  [2, 'react'],
  [3, 'react-native'],
  [4, 'react-jsx'],
  [5, 'react-jsxdev'],
]);

const LIB_FILE = /^lib\.(.+)\.d\.ts$/u;

function ancestorOptions(file: string): Record<string, unknown> {
  const { options } = parsedTsconfig(file);
  const jsx = options.jsx === undefined ? undefined : JSX_NAMES.get(options.jsx);
  const lib = options.lib?.map((name) => path.basename(name).replace(LIB_FILE, '$1'));
  return {
    ...(jsx === undefined ? {} : { jsx }),
    ...(options.jsxImportSource === undefined ? {} : { jsxImportSource: options.jsxImportSource }),
    ...(lib === undefined ? {} : { lib }),
  };
}

export function withAncestorSourceOptions(text: string, projectDirectory: string): string {
  const ancestor = nearestAncestorTsconfig(projectDirectory);
  if (ancestor === undefined) {
    return text;
  }
  const options = ancestorOptions(ancestor);
  if (Object.keys(options).length === 0) {
    return text;
  }
  const config = fieldsOf(parseJson(text));
  const compilerOptions = { ...fieldsOf(config['compilerOptions']), ...options };
  return `${JSON.stringify({ ...config, compilerOptions }, null, 2)}\n`;
}
