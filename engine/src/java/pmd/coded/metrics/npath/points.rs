//! PMD's `CfPoint` and `CfVisitState`: how many paths lead to each place the count looks at. PMD's objects are shared
//! between states and change in place, so a point is an index here.

pub type Point = usize;

#[derive(Default)]
pub struct Points(Vec<i64>);

impl Points {
    pub fn new(&mut self, paths: i64) -> Point {
        self.0.push(paths);
        self.0.len() - 1
    }

    pub fn copy(&mut self, point: Point) -> Point {
        self.new(self.0[point])
    }

    pub fn paths(&self, point: Point) -> i64 {
        self.0[point]
    }

    /// Adds the paths of one point to another and gives that other point.
    pub fn connect(&mut self, from: Point, to: Point) -> Point {
        self.0[to] = self.0[to].saturating_add(self.0[from]);
        to
    }

    /// The paths of the state go on at another place, if that place exists, and none goes on from here.
    pub fn leave(&mut self, state: &State, to: Option<Point>) {
        if let Some(to) = to {
            self.connect(state.current, to);
        }
        self.0[state.current] = 0;
    }

    pub fn fork(&mut self, state: &State, from: Point) -> State {
        State {
            current: self.copy(from),
            ..state.clone()
        }
    }

    pub fn to_exit(&mut self, state: &State) -> i64 {
        let returned = self.connect(state.current, state.returned);
        let thrown = self.connect(returned, state.thrown);
        let looped = self.connect(thrown, state.looped);
        self.paths(looped)
    }
}

/// The paths before a decision, and those after it when it holds and when it does not.
#[derive(Clone, Copy)]
pub struct Decision {
    pub end: Point,
    pub holds: Point,
    pub fails: Point,
}

impl Decision {
    pub fn none(point: Point) -> Decision {
        Decision {
            end: point,
            holds: point,
            fails: point,
        }
    }

    pub fn negated(self) -> Decision {
        Decision {
            end: self.end,
            holds: self.fails,
            fails: self.holds,
        }
    }
}

/// Where a `break` or a `continue` goes, without a label and with one.
#[derive(Clone, Default)]
pub struct Targets {
    pub nearest: Option<Point>,
    named: Vec<(String, Point)>,
}

impl Targets {
    pub fn add(&mut self, labels: &[String], point: Point) {
        self.named.extend(labels.iter().map(|label| (label.clone(), point)));
    }

    pub fn of(&self, label: &str) -> Option<Point> {
        if label.is_empty() {
            return self.nearest;
        }
        let known = self.named.iter().rev().find(|(name, _)| name == label);
        known.map(|(_, point)| *point)
    }
}

#[derive(Clone)]
pub struct State {
    pub breaks: Targets,
    pub continues: Targets,
    pub yielded: Option<Point>,
    pub returned: Point,
    pub thrown: Point,
    pub looped: Point,
    pub current: Point,
}

impl State {
    pub fn new(points: &mut Points) -> State {
        State {
            breaks: Targets::default(),
            continues: Targets::default(),
            yielded: None,
            returned: points.new(0),
            thrown: points.new(0),
            looped: points.new(0),
            current: points.new(1),
        }
    }
}
