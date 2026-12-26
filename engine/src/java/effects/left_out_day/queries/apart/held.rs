use crate::java::bytecode::code::opcodes::{AASTORE, INVOKESTATIC};
use crate::java::bytecode::descriptor::arguments;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use rustc_hash::FxHashSet;

pub struct Side {
    pub calls: FxHashSet<usize>,
    pub mixed: bool,
}

struct Given<'f> {
    to: Vec<u32>,
    parts: Vec<Sources<'f>>,
}

pub struct Held<'f> {
    flow: &'f MethodFlow,
    given: Vec<Given<'f>>,
}

fn collects(owner: &str) -> bool {
    owner.starts_with("java/util/") || owner.ends_with("/BooleanBuilder")
}

impl<'f> Held<'f> {
    pub fn new(flow: &'f MethodFlow) -> Held<'f> {
        let origins = Origins::new(flow);
        let fills = |at: &usize| {
            flow.is(*at, AASTORE)
                || !flow.is(*at, INVOKESTATIC) && flow.call(*at).is_some_and(|call| collects(&call.owner))
        };
        let one = |at: usize| {
            let of = flow.operands(at);
            let to = origins.identity(of.first().copied()).terminals.items().to_vec();
            let parts = of.into_iter().skip(1).collect();
            Given { to, parts }
        };
        Held {
            flow,
            given: (0..flow.len()).filter(fills).map(one).collect(),
        }
    }

    fn ends(&self, value: Sources) -> Vec<u32> {
        Origins::new(self.flow).identity(Some(value)).terminals.items().to_vec()
    }

    fn parts(&self, object: u32) -> impl Iterator<Item = Sources<'f>> {
        self.given
            .iter()
            .filter(move |one| one.to.contains(&object))
            .flat_map(|one| one.parts.iter().copied())
    }

    pub fn of(&self, value: Sources) -> FxHashSet<usize> {
        let (mut open, mut seen) = (self.ends(value), FxHashSet::default());
        while let Some(next) = open.pop() {
            if !seen.insert(next as usize) {
                continue;
            }
            let own = self.flow.operands(next as usize).into_iter();
            open.extend(own.chain(self.parts(next)).flat_map(|part| self.ends(part)));
        }
        seen
    }

    pub fn whole(&self, value: Sources) -> Side {
        Side {
            calls: self.of(value),
            mixed: false,
        }
    }

    fn each(&self, value: Sources) -> Vec<Side> {
        let ends = self.ends(value).into_iter();
        let filled = ends.flat_map(|end| {
            let listed = self.flow.calls_one_of(end as usize, &["toArray"]);
            let of = self.flow.receiver(end as usize).filter(|_| listed);
            of.map_or(vec![end], |of| self.ends(of))
        });
        let sides = filled
            .flat_map(|object| self.parts(object))
            .map(|part| self.whole(part));
        sides
            .chain([Side {
                calls: self.of(value),
                mixed: true,
            }])
            .collect()
    }

    pub fn arguments(&self, call: usize) -> Vec<Sources<'f>> {
        let own = usize::from(!self.flow.is(call, INVOKESTATIC));
        self.flow.operands(call).into_iter().skip(own).collect()
    }

    pub fn alternatives(&self, call: usize) -> Vec<Side> {
        let kinds = self
            .flow
            .call(call)
            .map_or(Vec::new(), |member| arguments(&member.desc));
        let one = |(value, kind): (Sources<'f>, &str)| {
            if kind.starts_with('[') || kind.starts_with("Ljava/util/") {
                self.each(value)
            } else {
                vec![self.whole(value)]
            }
        };
        self.arguments(call).into_iter().zip(kinds).flat_map(one).collect()
    }
}
