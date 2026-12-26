mod loops;
mod reading;
mod uses;

use super::{Frame, Size, Sizes};
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::descriptor;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
pub(super) use uses::Use;

const LISTS: &[&str] = &["java/util/ArrayList", "java/util/LinkedList"];
const ADDS: &[&str] = &["add", "addAll", "addFirst", "addLast"];

pub(super) fn holds(flow: &MethodFlow, value: Option<Sources<'_>>, at: usize) -> bool {
    Origins::new(flow).identity(value).terminals.contains(at as u32)
}

fn only(flow: &MethodFlow, value: Option<Sources<'_>>, at: usize) -> bool {
    let terminals = Origins::new(flow).identity(value).terminals;
    terminals.items() == [at as u32]
}

impl Sizes<'_> {
    pub(super) fn new_collection(&self, frame: &Frame<'_>, made: usize, depth: usize) -> Size {
        let flow = &frame.flow;
        let kind = match flow.insn(made).map(|insn| &insn.operand) {
            Some(Operand::Type(kind)) => &**kind,
            _ => "",
        };
        if !LISTS.contains(&kind) {
            return Size::Unknown;
        }
        let (mut copied, mut adds, mut grown) = (None, false, None);
        let (mut left, mut grows_at) = (flow.len(), flow.len());
        for found in self.uses(flow, &|value| holds(flow, value, made)) {
            let at = found.at();
            let growth = match found {
                Use::Read(_) => None,
                Use::Leaves(_) => {
                    left = left.min(at);
                    None
                }
                Use::Constructed(_) => {
                    let arguments = flow
                        .call(at)
                        .map_or_else(Vec::new, |call| descriptor::arguments(&call.desc));
                    if arguments.first().is_some_and(|kind| kind.ends_with("/Collection;")) {
                        copied = Some(self.value(frame, flow.argument(at, 0), depth + 1));
                    }
                    None
                }
                Use::Added(_) => {
                    adds = true;
                    if !flow.calls_one_of(at, ADDS) || !only(flow, flow.receiver(at), made) {
                        return Size::Unknown;
                    }
                    self.growth(frame, made, at, depth)
                }
                Use::Captured(_) => match self.appended(frame, made, at, depth) {
                    Some(appended) => {
                        adds = true;
                        appended
                    }
                    None => return Size::Unknown,
                },
                Use::Other(_) => return Size::Unknown,
            };
            if let Some(found) = growth {
                grows_at = grows_at.min(at);
                grown = grown.or(Some(found));
            }
        }
        match grown {
            Some(grown) if left > grows_at => grown,
            None if !adds => copied.unwrap_or(Size::Unknown),
            _ => Size::Unknown,
        }
    }

    fn growth(&self, frame: &Frame<'_>, made: usize, at: usize, depth: usize) -> Option<Size> {
        let flow = &frame.flow;
        let loops = self.program.loops(flow);
        let around: Vec<_> = loops
            .iter()
            .filter(|found| found.contains(at) && !found.contains(made))
            .collect();
        if !self.always(frame, at, depth) {
            return None;
        }
        let mut over = None;
        for found in &around {
            if !Self::runs_through(flow, found) {
                return None;
            }
            match self.looped(frame, found, depth) {
                Some(size @ Size::Data { .. }) => over = over.or(Some(size)),
                Some(Size::Fixed) => {}
                _ => return None,
            }
        }
        if flow.calls_one_of(at, &["addAll"]) {
            let last = flow
                .call(at)
                .map_or(0, |call| descriptor::argument_count(&call.desc).saturating_sub(1));
            let added = self.value(frame, flow.argument(at, last), depth + 1);
            over = over.or(Some(added).filter(Size::is_data));
        }
        over
    }
}
