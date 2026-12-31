//! `MaxValueOverflow`: arithmetic on a value that can be the largest `int` or `long`, used as an index, length, bound
//! or in a comparison.
mod bounds;
mod carriers;
mod sums;
mod values;

use super::{Main, Row, row};
use carriers::{Carriers, NumberKind};
use rayon::prelude::*;
use serde_json::json;

pub fn rows(main: &[Main]) -> Vec<Row> {
    let sources: Vec<_> = main.iter().map(|main| &main.source).collect();
    let carriers = Carriers::collect(&sources);
    main.par_iter()
        .enumerate()
        .flat_map_iter(|(number, file)| {
            sums::find(&carriers, &file.source, number).into_iter().map(|sum| {
                let kind = match sum.kind {
                    NumberKind::Int => "int",
                    NumberKind::Long => "long",
                };
                row(
                    file.display,
                    sum.line,
                    json!({ "name": sum.name, "kind": kind, "text": sum.text }),
                )
            })
        })
        .collect()
}
