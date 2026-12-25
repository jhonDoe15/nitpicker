use super::Walk;
use super::values::OTHER;
use super::values::patterns::given;

impl Walk<'_, '_> {
    pub fn of_loop(&mut self, node: u32, is_endless: bool) {
        let Some(body) = self.view.field(node, "body") else {
            return;
        };
        let (before, depth) = (self.copied(), self.state.depth());
        if let Some(pattern) = self.view.field(node, "pattern") {
            given(self.view, pattern, OTHER)
                .into_iter()
                .for_each(|(name, value)| self.state.bind(name, value));
        }
        self.loops.push(None);
        self.eval(body);
        self.state.leave(depth);
        let left = self.loops.pop().flatten();
        if is_endless && left.is_none() {
            if self.state.is_hit && !self.outcome.is_kept {
                self.outcome.is_endless = true;
                let events = std::mem::take(&mut self.state.events);
                self.outcome.paths.push(events);
            }
            self.state.is_over = true;
            return;
        }
        let state = std::mem::take(&mut self.state);
        self.state = match left {
            Some(left) => state.joined(left.reopened()),
            None => state,
        };
        if self.state.because != before.because && !self.state.because.is_some_and(|because| self.may_return(because)) {
            self.state.because = before.because;
        }
        if !is_endless && !self.outcome.is_kept {
            let is_lost = self.state.is_over && self.state.is_hit && !before.is_hit;
            let state = std::mem::take(&mut self.state);
            self.state = if is_lost { state } else { state.joined(before) };
        }
    }

    fn may_return(&self, region: u32) -> bool {
        self.view
            .below(region)
            .any(|node| matches!(self.view.kind(node), "return_expression" | "try_expression"))
    }

    pub fn leaves_the_loop(&mut self) {
        let state = self.copied();
        if let Some(frame) = self.loops.last_mut() {
            *frame = Some(
                frame
                    .take()
                    .map_or_else(|| state.clone(), |held| held.joined(state.clone())),
            );
        }
        self.state.is_over = true;
    }
}
