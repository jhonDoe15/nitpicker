import { describe, expect, it } from 'vitest';
import { engine } from '../test-support/engine-report.mts';
import { cycleFindings, cycles } from './test-support/cycle-report.mts';

const ORDERS = 'package-cycle src/orders.rs cycle:orders';
const CUSTOMERS = 'package-cycle src/customers.rs cycle:customers';
const CUSTOMER =
  'pub struct Customer {\n    pub orders: Vec<crate::orders::Order>,\n}\n\npub fn count(value: u32) -> u32 {\n    value\n}\n';
const PLAIN_ORDER = 'pub struct Order {\n    pub total: u32,\n}\n';

function lib(...modules: string[]): string {
  return modules.map((module) => `pub mod ${module};\n`).join('');
}

function call(name: string, target: string): string {
  return `pub fn ${name}(value: u32) -> u32 {\n    ${target}(value)\n}\n`;
}

function twoModules(order: string): Record<string, string> {
  return {
    'src/lib.rs': lib('orders', 'customers'),
    'src/orders.rs': order,
    'src/customers.rs': CUSTOMER,
  };
}

describe.skipIf(engine === undefined)('modules that use each other', () => {
  it('reports both modules, at their own file, with the way out', () => {
    const files = twoModules(
      'use crate::customers::Customer;\n\npub struct Order {\n    pub customer: Box<Customer>,\n}\n',
    );

    expect(cycleFindings(files)).toEqual([
      {
        tool: 'coupling',
        rule: 'package-cycle',
        path: 'src/customers.rs',
        identity: 'cycle:customers',
        classification: 'descriptive',
        message:
          'Module customers is in a dependency cycle with orders. Move what both need down into one of them or into a third module, or invert one dependency behind a trait',
      },
      {
        tool: 'coupling',
        rule: 'package-cycle',
        path: 'src/orders.rs',
        identity: 'cycle:orders',
        classification: 'descriptive',
        message:
          'Module orders is in a dependency cycle with customers. Move what both need down into one of them or into a third module, or invert one dependency behind a trait',
      },
    ]);
  });

  it.each([
    [
      'a path written in a function body',
      `pub struct Order;\n\n${call('total', 'crate::customers::count')}`,
    ],
    ['super', 'use super::customers::Customer;\n\npub struct Order(pub Box<Customer>);\n'],
    ['a glob import', 'use crate::customers::*;\n\npub struct Order(pub Box<Customer>);\n'],
    [
      'a nested import',
      'use crate::{customers::{self}};\n\npub struct Order(pub Box<customers::Customer>);\n',
    ],
    [
      'a renamed import',
      'use crate::customers as people;\n\npub struct Order(pub Box<people::Customer>);\n',
    ],
    ['a public re-export', 'pub use crate::customers::Customer;\n\npub struct Order(pub u32);\n'],
    [
      'an import inside a function',
      'pub struct Order;\n\npub fn run() -> usize {\n    use crate::customers::Customer;\n    size_of::<Customer>()\n}\n',
    ],
  ])('sees the way back through %s', (_, order) => {
    expect(cycles(twoModules(order))).toEqual([CUSTOMERS, ORDERS]);
  });

  it('sees the way back through a name that the crate root hands on', () => {
    const files = {
      ...twoModules('use crate::Customer;\n\npub struct Order(pub Box<Customer>);\n'),
      'src/lib.rs': `${lib('orders', 'customers')}pub use customers::Customer;\n`,
    };

    expect(cycles(files)).toEqual([CUSTOMERS, ORDERS]);
  });

  it('reports a ring of three, each module once', () => {
    const files = {
      'src/lib.rs': lib('parse', 'plan', 'run', 'show'),
      'src/parse.rs': call('parse', 'crate::plan::plan'),
      'src/plan.rs': call('plan', 'crate::run::run'),
      'src/run.rs': call('run', 'crate::parse::parse'),
      'src/show.rs': call('show', 'crate::run::run'),
    };

    expect(cycles(files)).toEqual([
      'package-cycle src/parse.rs cycle:parse',
      'package-cycle src/plan.rs cycle:plan',
      'package-cycle src/run.rs cycle:run',
    ]);
  });

  it('counts a module with its whole folder, in either way of writing it', () => {
    const files = {
      'src/lib.rs': lib('billing', 'stock'),
      'src/billing/mod.rs': lib('price', 'invoice'),
      'src/billing/price.rs': 'pub fn price(id: u32) -> u32 {\n    id * 2\n}\n',
      'src/billing/invoice.rs': call('invoice', 'crate::stock::level::level'),
      'src/stock.rs': lib('level', 'value'),
      'src/stock/level.rs': 'pub fn level(id: u32) -> u32 {\n    id + 3\n}\n',
      'src/stock/value.rs': call('value', 'crate::billing::price::price'),
    };

    expect(cycles(files)).toEqual([
      'package-cycle src/billing/mod.rs cycle:billing',
      'package-cycle src/stock.rs cycle:stock',
    ]);
  });

  it('compares folders inside one module too, and names them from the crate root', () => {
    const files = {
      'crates/shop/src/lib.rs': lib('api'),
      'crates/shop/src/api.rs': lib('read', 'write'),
      'crates/shop/src/api/read/mod.rs': lib('rows'),
      'crates/shop/src/api/read/rows.rs': call('rows', 'crate::api::write::lock'),
      'crates/shop/src/api/write/mod.rs': `${lib('batch')}pub fn lock(value: u32) -> u32 {\n    value\n}\n`,
      'crates/shop/src/api/write/batch.rs': call('batch', 'super::super::read::rows::rows'),
    };

    expect(cycles(files)).toEqual([
      'package-cycle crates/shop/src/api/read/mod.rs cycle:api::read',
      'package-cycle crates/shop/src/api/write/mod.rs cycle:api::write',
    ]);
  });
});

describe.skipIf(engine === undefined)('modules without a cycle', () => {
  it('stays silent when two modules share a third one', () => {
    const files = {
      'src/lib.rs': lib('top', 'left', 'right', 'base'),
      'src/top.rs': `${call('one', 'crate::left::left')}${call('two', 'crate::right::right')}`,
      'src/left.rs': call('left', 'crate::base::base'),
      'src/right.rs': call('right', 'crate::base::base'),
      'src/base.rs': 'pub fn base(value: u32) -> u32 {\n    value\n}\n',
    };

    expect(cycles(files)).toEqual([]);
  });

  it('lets a module and the modules under it use each other', () => {
    const files = {
      'src/lib.rs': lib('scan'),
      'src/scan/mod.rs': `${lib('lines')}pub struct Shared(pub u32);\n${call('run', 'lines::lines')}`,
      'src/scan/lines/mod.rs': `${lib('words')}use super::Shared;\n\npub fn lines(value: u32) -> u32 {\n    Shared(value).0\n}\n`,
      'src/scan/lines/words.rs':
        'pub fn words(shared: &crate::scan::Shared) -> u32 {\n    shared.0\n}\n',
    };

    expect(cycles(files)).toEqual([]);
  });

  it('lets two files inside one module use each other, as two classes of one package do', () => {
    const files = {
      'src/lib.rs': lib('shop'),
      'src/shop/mod.rs': lib('order', 'customer'),
      'src/shop/order.rs': 'pub struct Order(pub Box<super::customer::Customer>);\n',
      'src/shop/customer.rs': 'pub struct Customer(pub Vec<super::order::Order>);\n',
    };

    expect(cycles(files)).toEqual([]);
  });

  it('counts a file inside a module as that module, also beside a folder in it', () => {
    const files = {
      'src/lib.rs': lib('shop'),
      'src/shop/mod.rs': lib('order', 'store'),
      'src/shop/order.rs': call('order', 'super::store::rows::rows'),
      'src/shop/store/mod.rs': lib('rows'),
      'src/shop/store/rows.rs': call('rows', 'crate::shop::order::order'),
    };

    expect(cycles(files)).toEqual([]);
  });

  it('leaves out the crate root, which names every module', () => {
    const files = {
      'src/main.rs': `mod setup;\npub const LIMIT: u32 = 4;\n\nfn main() {\n    setup::setup();\n}\n`,
      'src/setup.rs': 'pub fn setup() -> u32 {\n    crate::LIMIT\n}\n',
    };

    expect(cycles(files)).toEqual([]);
  });

  it('keeps modules of one name in two crates apart', () => {
    const files = {
      'crates/a/src/lib.rs': lib('orders', 'customers'),
      'crates/a/src/orders.rs': call('order', 'crate::customers::customer'),
      'crates/a/src/customers.rs': 'pub fn customer(value: u32) -> u32 {\n    value\n}\n',
      'crates/b/src/lib.rs': lib('orders', 'customers'),
      'crates/b/src/orders.rs': 'pub fn order(value: u32) -> u32 {\n    value\n}\n',
      'crates/b/src/customers.rs': call('customer', 'crate::orders::order'),
    };

    expect(cycles(files)).toEqual([]);
  });

  it.each([
    [
      'tests at the end of the file',
      `${PLAIN_ORDER}\n#[cfg(test)]\nmod tests {\n    use crate::customers::Customer;\n\n    #[test]\n    fn holds_orders() {\n        assert!(Customer { orders: vec![] }.orders.is_empty());\n    }\n}\n`,
    ],
    [
      'a name in a text or a comment',
      `${PLAIN_ORDER}\n// see crate::customers::Customer\npub const HELP: &str = "crate::customers::Customer";\n`,
    ],
    [
      'a module of a library with the same name',
      `use shop_core::customers::Customer;\n\n${PLAIN_ORDER}pub struct Held(pub Customer);\n`,
    ],
    ['a generated file', '// @generated\npub struct Order(pub Box<crate::customers::Customer>);\n'],
  ])('does not take %s as the way back', (_, order) => {
    expect(cycles(twoModules(order))).toEqual([]);
  });

  it('does not take a test module in its own file as the way back', () => {
    const files = {
      ...twoModules(`${PLAIN_ORDER}\n#[cfg(test)]\nmod tests;\n`),
      'src/orders/tests.rs':
        'use crate::customers::Customer;\n\n#[test]\nfn holds_orders() {\n    assert!(Customer { orders: vec![] }.orders.is_empty());\n}\n',
    };

    expect(cycles(files)).toEqual([]);
  });

  it('has no file to report a module written inline at', () => {
    const files = {
      'src/lib.rs': `pub mod shell {\n    pub mod orders;\n}\n${lib('customers')}`,
      'src/shell/orders.rs': `use crate::customers::Customer;\n\npub struct Order(pub Box<Customer>);\n`,
      'src/customers.rs': CUSTOMER.replace('crate::orders::', 'crate::shell::orders::'),
    };

    expect(cycles(files)).toEqual([]);
  });
});
