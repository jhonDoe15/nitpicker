//! `state/Evidence.java`: what clears a write the request-state rule would report. A handler mapped under an `admin`
//! or `management` path segment is an operator's endpoint, not a user's request, so what it writes is not request
//! data (#4224); and a map field that holds meters or throttles by key (`Map<String, Counter>`, `Map<String, Bucket>`) is
//! shared on purpose: request data only picks the key, never the value another request reads back.
pub mod sources;

use super::super::Classes;
use super::super::signature::{self, JType};
use crate::java::types::compiled::{Annotation, CompiledField, CompiledMethod, Value};

const MAPPING: &str = "org.springframework.web.bind.annotation.RequestMapping";
const ADMIN_SEGMENTS: [&str; 2] = ["admin", "management"];
const METERS: [&str; 14] = [
    "io.micrometer.core.instrument.Counter",
    "io.micrometer.core.instrument.Timer",
    "io.micrometer.core.instrument.Gauge",
    "io.micrometer.core.instrument.DistributionSummary",
    "io.micrometer.core.instrument.LongTaskTimer",
    "io.micrometer.core.instrument.Meter",
    "io.github.bucket4j.Bucket",
    "io.github.bucket4j.BlockingBucket",
    "com.google.common.util.concurrent.RateLimiter",
    "io.github.resilience4j.ratelimiter.RateLimiter",
    "java.util.concurrent.Semaphore",
    "java.util.concurrent.atomic.AtomicInteger",
    "java.util.concurrent.atomic.AtomicLong",
    "java.util.concurrent.atomic.LongAdder",
];

/// `adminOnly`: a declaration of the method, or the class that declares it, maps it under an admin path segment
/// written on the mapping itself (a composed annotation's default path does not count).
/// `declarations` pairs each declaration with the binary name of its class.
pub fn admin_only(classes: &Classes, declarations: &[(String, &CompiledMethod)]) -> bool {
    declarations.iter().any(|(owner, method)| {
        let owner = classes
            .class(owner)
            .map_or(&[][..], |class| class.annotation_values.as_slice());
        method
            .annotation_values
            .iter()
            .chain(owner)
            .filter(|annotation| classes.meta_in(std::slice::from_ref(&annotation.name), MAPPING))
            .any(admin_paths)
    })
}

fn admin_paths(annotation: &Annotation) -> bool {
    annotation
        .elements
        .iter()
        .filter(|(element, _)| element == "value" || element == "path")
        .any(|(_, value)| texts(value).any(admin_path))
}

fn texts(value: &Value) -> Box<dyn Iterator<Item = &str> + '_> {
    match value {
        Value::Text(text) => Box::new(std::iter::once(text.as_str())),
        Value::Array(values) => Box::new(values.iter().filter_map(|value| {
            if let Value::Text(text) = value {
                Some(text.as_str())
            } else {
                None
            }
        })),
        _ => Box::new(std::iter::empty()),
    }
}

fn admin_path(path: &str) -> bool {
    path.split('/')
        .any(|segment| ADMIN_SEGMENTS.contains(&segment.to_lowercase().as_str()))
}

/// `holdsMeters`: the field is a map whose value type argument is a meter or throttle.
pub fn holds_meters(classes: &Classes, field: &CompiledField) -> bool {
    let Some(JType::Class(raw, arguments)) = field.signature.as_deref().and_then(signature::field) else {
        return false;
    };
    if !classes.assignable(&raw, "java.util.Map") {
        return false;
    }
    let value = match arguments.last() {
        Some(JType::Wildcard(upper, _)) if !upper.is_empty() => &upper[0],
        Some(found) => found,
        None => return false,
    };
    matches!(value, JType::Class(name, _) if METERS.contains(&name.as_str()))
}

#[cfg(test)]
mod tests {
    use super::admin_path;

    #[test]
    fn an_admin_segment_is_a_whole_segment_in_any_case() {
        assert!(admin_path("/Admin/settings"));
        assert!(admin_path("management"));
        assert!(!admin_path("/administrators"));
        assert!(!admin_path("/settings"));
    }
}
