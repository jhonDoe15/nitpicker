//! `UnpagedListing`: a listing of an object store or a search index that reads the first page only.
use super::calls::Call;
use crate::java::review::source::{At, Source, Span};
use crate::java::review::{Row, row};
use serde_json::json;

struct Service {
    kind: &'static str,
    imports: &'static [&'static str],
    calls: &'static [&'static str],
    arguments: usize,
    /// Names of a method body that goes on to the next page.
    markers: &'static [&'static str],
    /// Whether a call in a loop reads all pages.
    loops: bool,
}

const SERVICES: [Service; 2] = [
    Service {
        kind: "listing",
        imports: &[
            "software.amazon.awssdk.services.s3",
            "com.amazonaws.services.s3",
            "com.aliyun.oss",
            "com.qcloud.cos",
            "com.obs",
        ],
        calls: &["listObjectsV2", "listObjects", "listObjectVersions"],
        arguments: 1,
        markers: &[
            "isTruncated",
            "nextContinuationToken",
            "getNextContinuationToken",
            "getNextMarker",
            "nextMarker",
            "continuationToken",
            "listNextBatchOfObjects",
            "isTruncatedV2",
            "getNextKeyMarker",
            "nextKeyMarker",
            "marker",
            "startAfter",
        ],
        loops: false,
    },
    Service {
        kind: "search",
        imports: &["redis.clients.jedis"],
        calls: &["ftSearch"],
        arguments: 2,
        markers: &["limit", "Limit"],
        loops: true,
    },
];

fn asks_one_key(source: &Source, body: Span) -> bool {
    (body.from..body.to).any(|index| {
        matches!(source.text(index), "maxKeys" | "withMaxKeys" | "setMaxKeys")
            && matches!(source.text(index + 1), "(" | "=")
            && source.text(index + 2) == "1"
    })
}

fn is_in_loop(source: &Source, index: At) -> bool {
    source.openers(index).any(|open| {
        source.text(open) == "{"
            && match source.text(open - 1) {
                "do" => true,
                ")" => matches!(source.text(source.partner(open - 1) - 1), "while" | "for"),
                _ => false,
            }
    })
}

fn is_unpaged(source: &Source, call: &Call, service: &Service) -> bool {
    let Some(frame) = source.frame_at(call.index).filter(|_| call.receiver.is_some()) else {
        return false;
    };
    let body = source.frames[frame].body;
    let pages =
        (body.from..body.to).any(|index| service.markers.contains(&source.text(index)) && source.is_name(index));
    !pages && !asks_one_key(source, body) && !(service.loops && is_in_loop(source, call.index))
}

pub fn rows(display: &str, source: &Source, calls: &[Call]) -> Vec<Row> {
    let calls = calls.iter().filter_map(|call| {
        let service = SERVICES.iter().find(|service| service.calls.contains(&call.name))?;
        Some((call, service))
    });
    let mut found: Vec<(&Call, &Service)> = calls
        .filter(|(call, service)| call.arguments.len() == service.arguments && is_unpaged(source, call, service))
        .collect();
    if !found.is_empty() {
        let text = source.joined(Span::new(0, source.len()));
        found.retain(|(_, service)| {
            let mut imports = service.imports.iter();
            imports.any(|package| text.contains(&format!("import{package}")))
        });
    }
    found
        .into_iter()
        .map(|(call, service)| {
            row(
                display,
                call.line,
                json!({ "name": call.name, "key": call.name, "kind": service.kind }),
            )
        })
        .collect()
}
