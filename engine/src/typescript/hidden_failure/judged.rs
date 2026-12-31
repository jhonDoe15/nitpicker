use super::consumers::{Consumer, Library};
use super::judge::{self, Body, Helpers, Site};
use super::losses;
use super::losses::facts::Facts;
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use std::path::PathBuf;

pub enum Hidden {
    Here(&'static str),
    Helper { name: String, file: PathBuf, answers: bool },
}

pub struct Found<'w> {
    pub site: At<'w>,
    pub start: u32,
    pub library: Library,
    pub subject: String,
    pub hidden: Hidden,
}

struct Judging<'w, 'c> {
    world: &'c World<'w>,
    consumer: &'c Consumer<'w>,
    facts: &'c Facts,
    body: Body<'w, 'c>,
}

fn how(site: &Site) -> &'static str {
    match () {
        () if site.returns => "returns the failure as the result of the job",
        () if site.is_empty => "drops the failure",
        () => "only logs the failure",
    }
}

impl<'w> Judging<'w, '_> {
    fn found(&self, site: At<'w>, start: u32, hidden: Hidden) -> Found<'w> {
        Found {
            site,
            start,
            library: self.consumer.library,
            subject: self.consumer.subject.clone(),
            hidden,
        }
    }

    fn is_heard(&self) -> bool {
        losses::is_read(self.world, self.consumer, self.facts)
    }

    fn loses(&self, site: &Site<'w>, work: &[At<'w>]) -> bool {
        self.body.stands_alone(site.region)
            && self.body.settles(site)
            && !losses::is_accepted_name(self.world, self.consumer, work)
    }

    fn caught(&self) -> Vec<Found<'w>> {
        judge::hidden(self.world, self.consumer.handler)
            .into_iter()
            .filter(|site| self.loses(site, &self.body.work_in(site.protected)))
            .filter(|site| !(site.returns && self.is_heard()))
            .map(|site| self.found(site.region, site.start, Hidden::Here(how(&site))))
            .collect()
    }

    fn helper(&self, helpers: &mut Helpers, call: At<'w>) -> Option<Found<'w>> {
        let (function, answers) = helpers.hiding(self.world, call)?;
        let is_lost = self.loses(&Site::of_call(call), &[call])
            && judge::ends_quietly(self.world, call)
            && !(answers && self.is_heard());
        let hidden = Hidden::Helper {
            name: call.called().to_string(),
            file: function.file.path.clone(),
            answers,
        };
        is_lost.then(|| self.found(call, call.span().start, hidden))
    }

    fn handed_on(&self) -> Vec<Found<'w>> {
        let mut helpers = Helpers::default();
        let calls = self.body.calls().into_iter();
        calls.filter_map(|call| self.helper(&mut helpers, call)).collect()
    }
}

pub fn judged<'w>(world: &World<'w>, consumer: &Consumer<'w>, facts: &Facts) -> Vec<Found<'w>> {
    if losses::comes_again(consumer, facts) {
        return Vec::new();
    }
    let body = Body::of(world, consumer.handler, Some(consumer));
    let judging = Judging {
        world,
        consumer,
        facts,
        body,
    };
    let mut found = judging.caught();
    found.extend(judging.handed_on());
    found
}
