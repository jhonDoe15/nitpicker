use crate::java::bytecode::annotations::{Annotation, Element};
use crate::java::bytecode::class::Field;
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::classes::store::Loaded;
use regex::Regex;
use std::sync::LazyLock;

const MOMENTS: &[&str] = &[
    "Ljava/time/LocalDateTime;",
    "Ljava/time/Instant;",
    "Ljava/time/OffsetDateTime;",
    "Ljava/time/ZonedDateTime;",
    "Ljava/sql/Timestamp;",
    "Ljava/util/Date;",
    "Ljava/lang/Long;",
    "J",
];
const FROM_THE_CLOCK: &[&str] = &[
    "Lorg/hibernate/annotations/CreationTimestamp;",
    "Lorg/hibernate/annotations/UpdateTimestamp;",
    "Lorg/hibernate/annotations/CurrentTimestamp;",
    "Lorg/springframework/data/annotation/CreatedDate;",
    "Lorg/springframework/data/annotation/LastModifiedDate;",
];
const TEMPORAL: &[&str] = &["Ljakarta/persistence/Temporal;", "Ljavax/persistence/Temporal;"];
const COLUMN: &[&str] = &["Ljakarta/persistence/Column;", "Ljavax/persistence/Column;"];
const STORED: &[&str] = &[
    "Ljakarta/persistence/Entity;",
    "Ljavax/persistence/Entity;",
    "Ljakarta/persistence/MappedSuperclass;",
    "Ljavax/persistence/MappedSuperclass;",
    "Ljakarta/persistence/Embeddable;",
    "Ljavax/persistence/Embeddable;",
    "Lorg/springframework/data/mongodb/core/mapping/Document;",
    "Lorg/springframework/data/relational/core/mapping/Table;",
    "Lcom/baomidou/mybatisplus/annotation/TableName;",
];
static DAY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*date\b").expect("pattern"));
static CLOCK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)current_timestamp|\bnow\s*\(|sysdate|getdate\s*\(").expect("pattern"));

pub fn holds_moments(desc: &str) -> bool {
    MOMENTS.contains(&desc)
}

pub fn stored(class: &Loaded) -> bool {
    class.class.any_annotation(STORED).is_some()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Seen {
    pub moment: bool,
    pub day: bool,
}

impl Seen {
    pub fn and(self, other: Seen) -> Seen {
        Seen {
            moment: self.moment || other.moment,
            day: self.day || other.day,
        }
    }
}

fn annotations_of<'c>(class: &'c Loaded, field: &'c Field) -> Vec<&'c Annotation> {
    let name = field.name.to_lowercase();
    let getters = class.class.methods.iter().filter(|method| {
        method.desc.starts_with("()")
            && method
                .name
                .strip_prefix("get")
                .is_some_and(|rest| rest.to_lowercase() == name)
    });
    field
        .annotations()
        .chain(getters.flat_map(crate::java::effects::classes::annotations::Annotated::annotations))
        .collect()
}

pub fn declared(class: &Loaded, field: &Field) -> Seen {
    let written = annotations_of(class, field);
    let one = |descs: &[&str]| written.iter().find(|one| descs.contains(&&*one.desc)).copied();
    let column = annotations::strings(one(COLUMN), "columnDefinition").concat();
    let kind = annotations::value(one(TEMPORAL), "value");
    let by_type = matches!(kind, Some(Element::Enum(_, kind)) if &**kind == "DATE");
    Seen {
        moment: one(FROM_THE_CLOCK).is_some() || CLOCK.is_match(&column),
        day: !holds_moments(&field.desc) || by_type || DAY.is_match(&column),
    }
}
