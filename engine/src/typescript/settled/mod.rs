//! `settled-files --files <list> --options <json> [--out <file>]`: the scripts, JSON and YAML files that are
//! formatted, so that Prettier does not have to read them. A script is one when oxfmt's formatter prints it as it
//! stands and it holds nothing the two are known to print in different ways. The options are Prettier's, all of them;
//! with an option or a value that the formatter does not have, no file is settled. The output is one display path a
//! line.
mod apart;
mod embedded;
mod json;
mod options;
mod parses;
mod unions;
mod yaml;

use super::depth::text_too_deep;
use crate::cli::args::{self, Args};
use crate::engine::guard;
use formatter_allocator::Allocator;
use options::{DataLayout, Options};
use oxc_formatter::{JsFormatOptions, ObjectWrap, Source, SourceType, format_program, parse_for_format};
use oxc_parser::ParseOptions;
use rayon::prelude::*;

const PASS: &str = "settled-files";

/// The text as the formatter prints it; nothing for a text that does not parse or that holds another language.
fn printed(file: &str, text: &str, options: JsFormatOptions) -> Option<String> {
    if text.trim().is_empty() {
        return Some(String::new());
    }
    let own_type = oxc_span::SourceType::from_path(file).ok()?;
    if text_too_deep(text, own_type, ParseOptions::default()) {
        return None;
    }
    if !parses::surely_parses(text, own_type) {
        return None;
    }
    let allocator = Allocator::default();
    let source = Source::from_str(text, SourceType::from_path(file).ok()?, &allocator);
    let parsed = parse_for_format(source);
    if !parsed.diagnostics.is_empty() || embedded::has_embedded(text, &parsed.program) {
        return None;
    }
    let formatted = format_program(&allocator, allocator.alloc(parsed.program), options);
    Some(formatted.print().ok()?.into_code())
}

fn is_settled(file: &str, text: &str, (options, layout): &(JsFormatOptions, DataLayout)) -> bool {
    if file.ends_with(".json") {
        return json::is_settled(file, text, layout);
    }
    if file.ends_with(".yaml") || file.ends_with(".yml") {
        return yaml::is_settled(text, layout);
    }
    let width = usize::from(options.line_width.value());
    !matches!(options.object_wrap, ObjectWrap::Collapse)
        && !apart::is_printed_apart(file, text, width)
        && printed(file, text, options.clone())
            .is_some_and(|print| text == print || unions::differs_only_in_joined(text, &print, width))
}

/// The display paths of the settled files among pairs of a path and a display path.
fn settled<'f>(files: &'f [(String, String)], options: &(JsFormatOptions, DataLayout)) -> Vec<&'f str> {
    let is_kept = |(path, display): &&(String, String)| {
        let settled = guard::file(PASS, display, || {
            std::fs::read_to_string(path).is_ok_and(|text| is_settled(path, &text, options))
        });
        settled.unwrap_or(false)
    };
    let kept = files.par_iter().filter(is_kept);
    kept.map(|(_, display)| display.as_str()).collect()
}

pub fn run(rest: &[String]) {
    let mut arguments = Args::new(PASS, rest);
    let (mut list, mut options, mut out) = (None, None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--files" => list = Some(arguments.value("--files")),
            "--options" => options = Some(arguments.value("--options")),
            "--out" => out = Some(arguments.value("--out")),
            other => arguments.unknown(other),
        }
    }
    let files: Vec<(String, String)> = args::lines(&arguments.required(list, "--files"))
        .iter()
        .filter_map(|line| line.split_once('\t'))
        .map(|(path, display)| (path.to_string(), display.to_string()))
        .collect();
    let options = Options::read(&arguments.required(options, "--options"));
    let settled = options.map_or_else(Vec::new, |options| settled(&files, &options));
    args::emit(out.as_deref(), &settled.join("\n"));
}
