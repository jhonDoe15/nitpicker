import { fileURLToPath } from 'node:url';
import { describe, expect, it, vi } from 'vitest';
import { buildEngine } from './cli.mts';

const ROOT = fileURLToPath(new URL('../../../', import.meta.url));

describe('npm run build:engine', () => {
  it('builds the engine of this repository and names the binary', () => {
    const prepare = vi.fn(() => 'engine/target/release/nitpicker-engine');
    const written: string[] = [];
    const environment = { RUSTFLAGS: '-D warnings' };

    buildEngine(environment, (text) => written.push(text), prepare);

    expect(prepare.mock.calls).toEqual([[ROOT, { mode: 'build', environment }]]);
    expect(written).toEqual(['Engine ready: engine/target/release/nitpicker-engine\n']);
  });
});
