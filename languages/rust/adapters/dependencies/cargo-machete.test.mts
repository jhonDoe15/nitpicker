import { describe, expect, it } from 'vitest';
import { temporaryRootMaker, writeFiles } from '../../../../core/test-support/temporary-roots.mts';
import { cargoMachete, unusedDependencyFindings } from './cargo-machete.mts';
import { replyingContext } from '../test-support/cargo-messages.mts';

const temporaryRoot = temporaryRootMaker('rust-machete-');

const OUTPUT = `cargo-machete found the following unused dependencies in this directory:
shop -- ./Cargo.toml:
\tryu
\titoa_old

core -- ./crates/core/Cargo.toml:
\tserde

If you believe cargo-machete has detected an unused dependency incorrectly,
`;

describe('cargo-machete', () => {
  it('reports each unused dependency on the Cargo.toml line that declares it', () => {
    const root = temporaryRoot();
    writeFiles(root, {
      'Cargo.toml':
        '[package]\nname = "shop"\n\n[dependencies]\nryu = "1"\nitoa_old = { package = "itoa", version = "0.4" }\n',
      'crates/core/Cargo.toml': '[package]\nname = "core"\n[dependencies]\nserde = "1"\n',
    });
    const { context, calls } = replyingContext(root, {
      status: 1,
      stdout: OUTPUT,
      stderr: 'Done!\n',
    });

    const findings = unusedDependencyFindings(root, cargoMachete(context));

    expect(calls).toEqual([['machete', '--skip-target-dir', '.']]);
    expect(
      findings.map(({ tool, rule, path, location, identity }) => [
        tool,
        rule,
        path,
        location?.line,
        identity,
      ]),
    ).toEqual([
      ['dependencies', 'unused-dependency', 'Cargo.toml', 5, 'unused-dependency:Cargo.toml:ryu'],
      [
        'dependencies',
        'unused-dependency',
        'Cargo.toml',
        6,
        'unused-dependency:Cargo.toml:itoa_old',
      ],
      [
        'dependencies',
        'unused-dependency',
        'crates/core/Cargo.toml',
        4,
        'unused-dependency:crates/core/Cargo.toml:serde',
      ],
    ]);
  });

  it('leaves out a manifest outside the project and places a missing dependency on no line', () => {
    const root = temporaryRoot();
    writeFiles(root, { 'Cargo.toml': '[package]\nname = "shop"\n[dependencies]\nryu = "1"\n' });

    const findings = unusedDependencyFindings(root, [
      { manifest: '../elsewhere/Cargo.toml', dependency: 'ryu' },
      { manifest: './Cargo.toml', dependency: 'gone' },
    ]);

    expect(findings.map(({ identity, location }) => [identity, location])).toEqual([
      ['unused-dependency:Cargo.toml:gone', undefined],
    ]);
  });

  it('fails when cargo-machete did not finish', () => {
    const { context } = replyingContext(temporaryRoot(), {
      status: 2,
      stdout: '',
      stderr: 'error',
    });

    expect(() => cargoMachete(context)).toThrow(/cargo machete exited 2/u);
  });
});
