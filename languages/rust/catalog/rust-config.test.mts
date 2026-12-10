import { describe, expect, it } from 'vitest';
import { validateConfig } from '../../../core/configuration/validate.mts';
import { RUST_PRESET, isRustFindingRule, validateRustConfig } from './rust-config.mts';

const preset = RUST_PRESET;

function validate(config: object): () => void {
  return () => {
    validateConfig({ preset, ...config });
  };
}

describe('the rust preset config', () => {
  it('accepts lint findings and shared rules as exception rules', () => {
    expect(
      validate({
        exceptions: [
          { rule: 'clippy/unwrap_used', paths: ['src/cli.rs'], reason: 'the CLI exits on it' },
          { rule: 'rustc/dead_code', paths: ['src/wip.rs'], reason: 'used by the next change' },
          { rule: 'file-lines-limit', paths: ['src/table.rs'], reason: 'one generated table' },
        ],
      }),
    ).not.toThrow();
  });

  it('rejects an exception rule of another tool', () => {
    expect(
      validate({
        exceptions: [{ rule: 'vet/printf', paths: ['src/a.rs'], reason: 'not a Rust tool' }],
      }),
    ).toThrow('"clippy/unwrap_used"');
  });

  it('rejects the TypeScript layout keys and the thresholds Rust does not check', () => {
    expect(validate({ react: { enabled: true } })).toThrow(
      `"react" is not supported with "preset": "${preset}"`,
    );
    expect(validate({ thresholds: { classMethods: 10 } })).toThrow('thresholds.classMethods');
    expect(validate({ thresholds: { fileLines: 400 } })).not.toThrow();
  });

  it('reads a finding rule as a lint tool and a name', () => {
    expect(isRustFindingRule('clippy/todo')).toBe(true);
    expect(isRustFindingRule('clippy/')).toBe(false);
    expect(isRustFindingRule('rustfmt/format')).toBe(false);
  });
});

describe('validateRustConfig', () => {
  it('leaves the configs of other presets and a config without exceptions alone', () => {
    expect(() => {
      validateRustConfig({ preset: 'typescript', react: { enabled: true } });
      validateRustConfig({ preset });
    }).not.toThrow();
  });
});
