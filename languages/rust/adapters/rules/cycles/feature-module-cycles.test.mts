import { describe, expect, it } from 'vitest';
import { engine } from '../test-support/engine-report.mts';
import { cycles } from './test-support/cycle-report.mts';

const LIB = 'pub mod features;\npub mod shared;\n';
const FEATURES = 'pub mod billing;\npub mod orders;\n';
const BASE = 'pub fn base(value: u32) -> u32 {\n    value\n}\n';
const FEATURE_CYCLES = [
  'feature-cycle src/features/billing/mod.rs',
  'feature-cycle src/features/orders/mod.rs',
];

function call(name: string, target: string): string {
  return `pub fn ${name}(value: u32) -> u32 {\n    ${target}(value)\n}\n`;
}

function project(files: Readonly<Record<string, string>>): Record<string, string> {
  return {
    'src/lib.rs': LIB,
    'src/shared.rs': BASE,
    'src/features/mod.rs': FEATURES,
    'src/features/billing/mod.rs': BASE,
    'src/features/orders/mod.rs': BASE,
    ...files,
  };
}

function rulesAndFiles(found: readonly string[]): string[] {
  return found.map((line) => line.split(' ').slice(0, 2).join(' '));
}

describe.skipIf(engine === undefined)('cycles between features', () => {
  it('leaves a cycle between two features to feature-cycle', () => {
    const files = project({
      'src/features/billing/mod.rs': call('bill', 'crate::features::orders::order'),
      'src/features/orders/mod.rs': call('order', 'crate::features::billing::bill'),
    });

    expect(rulesAndFiles(cycles(files))).toEqual(FEATURE_CYCLES);
  });

  it('reports it as package-cycle when the project has no feature folders', () => {
    const files = project({
      'src/features/billing/mod.rs': call('bill', 'crate::features::orders::order'),
      'src/features/orders/mod.rs': call('order', 'crate::features::billing::bill'),
    });

    expect(cycles(files, { layout: { featureRoots: [] } })).toEqual([
      'package-cycle src/features/billing/mod.rs cycle:features::billing',
      'package-cycle src/features/orders/mod.rs cycle:features::orders',
    ]);
  });

  it('finds a cycle between two features that runs through different files', () => {
    const files = project({
      'src/features/billing/mod.rs': 'pub mod send;\npub mod total;\n',
      'src/features/billing/send.rs': call('send', 'crate::features::orders::list::list'),
      'src/features/billing/total.rs': BASE,
      'src/features/orders/mod.rs': 'pub mod list;\npub mod place;\n',
      'src/features/orders/list.rs': call('list', 'crate::shared::base'),
      'src/features/orders/place.rs': call('place', 'crate::features::billing::total::base'),
    });

    expect(rulesAndFiles(cycles(files))).toEqual([
      'feature-cycle src/features/billing/send.rs',
      'feature-cycle src/features/orders/place.rs',
    ]);
  });

  it('reports a cycle between a feature and a module outside the feature folder', () => {
    const files = project({
      'src/shared.rs': call('base', 'crate::features::billing::bill'),
      'src/features/billing/mod.rs': call('bill', 'crate::shared::base'),
    });

    expect(cycles(files)).toEqual([
      'package-cycle src/features/mod.rs cycle:features',
      'package-cycle src/shared.rs cycle:shared',
    ]);
  });

  it('still reports two folders inside one feature', () => {
    const files = project({
      'src/features/orders/mod.rs': 'pub mod read;\npub mod write;\n',
      'src/features/orders/read/mod.rs': call('read', 'super::write::write'),
      'src/features/orders/write/mod.rs': call('write', 'super::read::read'),
    });

    expect(cycles(files)).toEqual([
      'package-cycle src/features/orders/read/mod.rs cycle:features::orders::read',
      'package-cycle src/features/orders/write/mod.rs cycle:features::orders::write',
    ]);
  });
});
