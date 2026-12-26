const CONFIG = `${JSON.stringify({ preset: 'rust' })}\n`;

const MANIFEST = `[package]
name = "shop"
version = "0.1.0"
edition = "2021"

[dependencies]
`;

const PRICE = `/// The price after a percentage discount, in cents.
#[must_use]
pub fn discounted(cents: u64, percent: u64) -> u64 {
    cents - cents * percent / 100
}

#[cfg(test)]
mod tests {
    use super::discounted;

    #[test]
    fn takes_the_discount_off() {
        assert_eq!(discounted(1000, 10), 900);
        assert_eq!("900".parse::<u64>().unwrap(), discounted(1000, 10));
    }
}
`;

const LIBRARY = `pub mod price;
`;

const GITIGNORE = `target/
`;

export const CRATE_FILES: Readonly<Record<string, string>> = {
  'nitpicker.config.json': CONFIG,
  'Cargo.toml': MANIFEST,
  '.gitignore': GITIGNORE,
  'src/lib.rs': LIBRARY,
  'src/price.rs': PRICE,
};

export const PANICKING_LOOKUP = `/// The first price, in cents.
///
/// # Panics
///
/// Panics when there are no prices.
#[must_use]
pub fn first(prices: &[u64]) -> u64 {
    *prices.first().unwrap()
}
`;

export const UNFORMATTED = `/// Twice the price.
#[must_use]
pub fn  doubled( cents: u64 ) -> u64 { cents * 2 }
`;

export const MISTYPED = `/// A price that is not a number.
#[must_use]
pub fn label() -> u64 {
    "free"
}
`;

export const TESTED_LOOKUP = `/// The last price, in cents, if there is one.
#[must_use]
pub fn last(prices: &[u64]) -> Option<u64> {
    prices.last().copied()
}

#[cfg(test)]
mod tests {
    use super::last;

    #[test]
    fn finds_the_last_price() {
        assert_eq!(last(&[1, 2]).unwrap(), 2);
    }
}
`;

function member(name: string): string {
  return `[package]\nname = "${name}"\nversion = "0.1.0"\nedition = "2021"\n`;
}

const WORKSPACE_MANIFEST = `${member('top')}
[workspace]
members = ["crates/*"]
resolver = "2"
`;

export const WORKSPACE_FILES: Readonly<Record<string, string>> = {
  'nitpicker.config.json': CONFIG,
  'Cargo.toml': WORKSPACE_MANIFEST,
  '.gitignore': GITIGNORE,
  'src/lib.rs': '',
  'crates/core/Cargo.toml': member('core-lib'),
  'crates/core/src/lib.rs': `#![deny(warnings)]\n\n/// One.\n#[must_use]\npub fn one() -> u8 {\n    1\n}\n`,
  'crates/cli/Cargo.toml': `${member('cli')}\n[dependencies]\ncore-lib = { path = "../core" }\n`,
  'crates/cli/src/main.rs': `fn main() {\n    println!("ready");\n}\n`,
};

export const PRINTING_MODULE = `/// Prints a greeting.
pub fn greet() {
    println!("hello");
}

/// The first price.
///
/// # Panics
///
/// Panics when there are no prices.
#[must_use]
pub fn first(prices: &[u64]) -> u64 {
    *prices.first().unwrap()
}
`;

export const UNWRAPPING_MAIN = `fn main() {
    let price = std::env::args().next().unwrap();
    println!("{price}");
}
`;

export const FAILING_PRICE = PRICE.replace(
  'assert_eq!(discounted(1000, 10), 900);',
  'assert_eq!(discounted(1000, 10), 901);',
);

export const UNTESTED_ROUNDING = `/// The price rounded down to whole units of 100 cents.
#[must_use]
pub fn whole(cents: u64) -> u64 {
    cents / 100 * 100
}
`;

export const WEAKLY_TESTED_AGE = `/// Whether a buyer of this age may buy without a guardian.
#[must_use]
pub fn is_adult(age: u8) -> bool {
    age >= 18
}

#[cfg(test)]
mod tests {
    use super::is_adult;

    #[test]
    fn grown_ups_are_adults() {
        assert!(is_adult(40));
    }
}
`;

export const MANIFEST_WITH_RISKY_DEPENDENCIES = `${MANIFEST}time = "=0.1.40"
itoa = { git = "https://github.com/dtolnay/itoa", tag = "1.0.11" }
`;

export const SOURCE_ONLY_CRATE_FILES: Readonly<Record<string, string>> = {
  ...CRATE_FILES,
  'nitpicker.config.json': `${JSON.stringify({ preset: 'rust', disable: ['build'] })}\n`,
};

export const FEATURE_CHANGE: Readonly<Record<string, string>> = {
  'src/lib.rs': 'pub mod features;\npub mod lookup;\npub mod price;\npub mod shared;\n',
  'src/features/mod.rs': 'pub mod billing;\npub mod orders;\n',
  'src/features/billing/mod.rs': 'pub mod rates;\npub mod store;\n',
  'src/features/billing/store/mod.rs': 'pub mod rows;\n',
  'src/features/billing/store/rows.rs': 'pub fn load() {}\n',
  'src/features/billing/rates.rs': 'pub fn charge() {\n    crate::features::orders::place();\n}\n',
  'src/features/orders/mod.rs':
    'use crate::features::billing::store::rows;\n\npub fn place() {\n    rows::load();\n}\n',
  'src/shared/mod.rs': 'pub mod money;\n',
  'src/shared/money.rs': 'pub use crate::features::orders::place;\n',
};

export const WIDE_FEES = `/// The price with every fee added, in cents.
#[must_use]
pub fn with_fees(cents: u64) -> u64 {
    cents${[10, 20, 30, 40, 50, 60, 70].map((fee) => `.saturating_add(${String(fee)})`).join('')}
}
`;
