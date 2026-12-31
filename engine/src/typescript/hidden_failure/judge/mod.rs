mod flows;
mod quiet;
mod sites;
mod work;

use super::consumers::{Consumer, Library};
use super::losses;
use super::losses::facts::Facts;
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use std::path::PathBuf;

pub enum Hidden {
    Here(&'static str),
    Helper {
        name: String,
        file: PathBuf,
        answers: bool,
    },
}

pub struct Found<'w> {
    pub site: At<'w>,
    pub start: u32,
    pub library: Library,
    pub subject: String,
    pub hidden: Hidden,
}

pub fn judged<'w>(world: &World<'w>, consumer: &Consumer<'w>, facts: &Facts) -> Vec<Found<'w>> {
    if losses::comes_again(consumer, facts) {
        return Vec::new();
    }
    let body = work::Body::of(world, consumer.handler, Some(consumer));
    let mut found = Vec::new();
    for site in sites::hidden(world, consumer.handler) {
        if !body.stands_alone(site.region) || !body.settles(&site) || losses::accepted(world, consumer, &body, &site) {
            continue;
        }
        if site.returns && losses::is_read(world, consumer, facts) {
            continue;
        }
        let how = match () {
            () if site.returns => "returns the failure as the result of the job",
            () if site.is_empty => "drops the failure",
            () => "only logs the failure",
        };
        found.push(Found {
            site: site.region,
            start: site.start,
            library: consumer.library,
            subject: consumer.subject.clone(),
            hidden: Hidden::Here(how),
        });
    }
    let mut helpers = sites::Helpers::default();
    for call in body.calls() {
        let Some((function, answers)) = helpers.hiding(world, call) else {
            continue;
        };
        let answers_to_nobody = !answers || !losses::is_read(world, consumer, facts);
        if !body.stands_alone(call)
            || !flows::ends_quietly(world, call)
            || !body.settles(&sites::Site::of_call(call))
            || losses::is_accepted_name(world, consumer, &[call])
            || !answers_to_nobody
        {
            continue;
        }
        found.push(Found {
            site: call,
            start: call.span().start,
            library: consumer.library,
            subject: consumer.subject.clone(),
            hidden: Hidden::Helper {
                name: call.called().to_string(),
                file: function.file.path.clone(),
                answers,
            },
        });
    }
    found
}

pub use sites::Site;
pub use flows::ends_after;
pub use work::Body;
