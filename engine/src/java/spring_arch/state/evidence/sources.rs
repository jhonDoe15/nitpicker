//! The request data a method reads: the arguments of a handler, a request object, an argument bound to the request,
//! and what the request or security context holder hands out.
use super::super::super::super::bytecode::descriptor;
use super::super::super::super::context::lifecycle::REQUEST_ANNOTATIONS;
use super::super::super::beans;
use super::super::super::web::parameter_annotations;
use super::super::flow::{ARG, MethodFlow, SOURCE};
use super::super::library::Library;
use super::super::{carries, declarations, dotted};
use crate::java::types::compiled::CompiledMethod;
use std::collections::BTreeMap;

/// What the web layer calls per request besides the request mappings of `context::lifecycle`. A message broker's
/// listener is not a request (#4224).
const OTHER_HANDLERS: [&str; 4] = [
    "org.springframework.messaging.simp.annotation.SubscribeMapping",
    "org.springframework.web.bind.annotation.ModelAttribute",
    "org.springframework.web.bind.annotation.InitBinder",
    "org.springframework.web.bind.annotation.ExceptionHandler",
];
const PARAMETERS: [&str; 15] = [
    "org.springframework.web.bind.annotation.RequestParam",
    "org.springframework.web.bind.annotation.PathVariable",
    "org.springframework.web.bind.annotation.RequestBody",
    "org.springframework.web.bind.annotation.RequestHeader",
    "org.springframework.web.bind.annotation.CookieValue",
    "org.springframework.web.bind.annotation.RequestPart",
    "org.springframework.web.bind.annotation.MatrixVariable",
    "org.springframework.web.bind.annotation.RequestAttribute",
    "org.springframework.web.bind.annotation.SessionAttribute",
    "org.springframework.web.bind.annotation.ModelAttribute",
    "org.springframework.messaging.handler.annotation.Payload",
    "org.springframework.messaging.handler.annotation.Header",
    "org.springframework.messaging.handler.annotation.Headers",
    "org.springframework.messaging.handler.annotation.DestinationVariable",
    "org.springframework.graphql.data.method.annotation.Argument",
];
const CONTINUATION: &str = "kotlin.coroutines.Continuation";

/// `sources`: the request data a method reads, by its id in the flow (`arg:<n>` or `source:<holder call>`) and as
/// the finding writes it.
pub fn sources(flow: &MethodFlow, method: Option<&CompiledMethod>, library: &Library) -> BTreeMap<String, String> {
    let classes = library.classes;
    let declared = method.map_or_default(|method| declarations(classes, &dotted(&flow.owner), method));
    let handler = declared.iter().any(|(_, found)| {
        carries(classes, &found.annotations, REQUEST_ANNOTATIONS)
            || carries(classes, &found.annotations, &OTHER_HANDLERS)
    });
    let is_bound = |index: usize| {
        declared
            .iter()
            .filter(|(_, found)| index < descriptor::argument_count(&found.descriptor))
            .any(|(_, found)| carries(classes, &parameter_annotations(found, index), &PARAMETERS))
    };
    let mut sources = BTreeMap::new();
    let first = usize::from(flow.instance);
    for (index, argument) in descriptor::arguments(&flow.desc).into_iter().enumerate() {
        let class_name = beans::descriptor_name(argument);
        let request = argument.starts_with('L') && library.is_request(&class_name);
        if (handler || request || is_bound(index)) && class_name != CONTINUATION {
            sources.insert(format!("{ARG}{}", index + first), written_argument(flow, index + first));
        }
    }
    for source in &flow.sources {
        sources.insert(source.to_string(), source[SOURCE.len()..].to_string());
    }
    sources
}

fn written_argument(flow: &MethodFlow, index: usize) -> String {
    let simple = flow.owner.rsplit(['/', '$']).next().unwrap_or(&flow.owner);
    let name = flow.argument_names.get(index).map_or("", String::as_str);
    format!("{simple}.{}({name})", flow.name)
}
