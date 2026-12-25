import { engineRuleFindings } from '../../test-support/engine-report.mts';
import { isCertain } from '../certain-results.mts';

export const MANIFEST = `[package]
name = "shop"
version = "0.1.0"
edition = "2024"

[dependencies]
regex = "1"
fancy-regex = "0.14"
lazy_static = "1"
`;

type Files = Readonly<Record<string, string>>;

/** The lines whose result the engine knows to have no failure to answer, by file. */
export function markedLines(files: Files, manifest = MANIFEST): string[] {
  return engineRuleFindings({ 'Cargo.toml': manifest, ...files })
    .filter(({ rule }) => isCertain(rule))
    .map(({ path, location }) => {
      const line = String(files[path]?.split('\n')[(location?.line ?? 0) - 1]);
      return line.slice((location?.column ?? 1) - 1).trim();
    });
}

/** Whether the code after `use regex::Regex;` has a mark. */
export function isMarked(code: string, manifest = MANIFEST): boolean {
  return markedLines({ 'src/lib.rs': `${HEADER}${code}\n` }, manifest).length > 0;
}

const HEADER = `use fancy_regex::Regex as Fancy;
use regex::{Regex, RegexBuilder, RegexSet, RegexSetBuilder, bytes};
use std::fmt::Write as _;
use std::sync::LazyLock;

const WORD: &str = r"[A-Za-z_]\\w*";
const OPEN: &str = "(";
static LISTED: &str = concat!("a|", "b");

`;
