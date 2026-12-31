import { afterEach, describe, expect, it, vi } from 'vitest';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { functionSpans } from '../../../../shared/engine/spans/function-spans.mts';
import { pythonSpans } from './python-spans.mts';

const { temporaryRoot } = useGitFixtures();
const CART =
  '@cached\ndef total():\n    return 1\n\nclass Cart:\n    def add(self):\n        pass\n';

function spansOf(
  files: Readonly<Record<string, string>>,
  listed: readonly string[],
  environment: Readonly<Record<string, string | undefined>> = process.env,
) {
  const root = temporaryRoot('nitpicker-python-spans-');
  writeFiles(root, files);
  const commands = [{ extensions: ['.py'], read: pythonSpans }];
  return Object.fromEntries(functionSpans(listed, { root, environment, commands }));
}

describe('pythonSpans', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('names functions with their classes, from the first decorator to the last line', () => {
    const files = {
      'cart.py': CART,
      'broken.py': 'def (\n',
      'deep.py': `x = ${'1 + '.repeat(100_000)}1\n`,
    };

    expect(spansOf(files, ['gone.py', 'broken.py', 'deep.py', 'cart.py'])).toEqual({
      'cart.py': [
        { name: 'total', startLine: 1, endLine: 3 },
        { name: 'Cart.add', startLine: 6, endLine: 7 },
      ],
    });
  });

  it('imports nothing from the project, even when the environment asks for it', () => {
    vi.stubEnv('PYTHONPATH', '.');
    const files = { 'ast.py': 'raise SystemExit(3)\n', 'cart.py': CART };

    expect(Object.keys(spansOf(files, Object.keys(files)))).toEqual(['cart.py']);
  });

  it('finds none without the engine', () => {
    const environment = { NITPICKER_ENGINE: 'off' };

    expect(spansOf({ 'cart.py': CART }, ['cart.py'], environment)).toEqual({});
  });
});
