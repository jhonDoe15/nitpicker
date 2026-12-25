//! refa's `DFAMinimizer`: Valmari (2012), "Fast brief practical DFA minimization", the coarsest partition of the
//! states that agrees with the final states and the labelled transitions.
struct Partition {
    elements: Vec<usize>,
    location: Vec<usize>,
    set_index: Vec<usize>,
    first: Vec<usize>,
    past: Vec<usize>,
    set_count: usize,
}

struct Work {
    marked: Vec<usize>,
    touched: Vec<usize>,
}

impl Partition {
    fn new(count: usize) -> Partition {
        Partition {
            elements: (0..count).collect(),
            location: (0..count).collect(),
            set_index: vec![0; count],
            first: vec![0; count + 1],
            past: {
                let mut past = vec![0; count + 1];
                past[0] = count;
                past
            },
            set_count: usize::from(count > 0),
        }
    }

    fn mark(&mut self, work: &mut Work, element: usize) {
        let set = self.set_index[element];
        let at = self.location[element];
        let swap = self.first[set] + work.marked[set];
        self.elements[at] = self.elements[swap];
        self.location[self.elements[at]] = at;
        self.elements[swap] = element;
        self.location[element] = swap;
        if work.marked[set] == 0 {
            work.touched.push(set);
        }
        work.marked[set] += 1;
    }

    fn split(&mut self, work: &mut Work) {
        while let Some(set) = work.touched.pop() {
            let cut = self.first[set] + work.marked[set];
            if cut == self.past[set] {
                work.marked[set] = 0;
                continue;
            }
            let fresh = self.set_count;
            if work.marked[set] <= self.past[set] - cut {
                self.first[fresh] = self.first[set];
                self.past[fresh] = cut;
                self.first[set] = cut;
            } else {
                self.past[fresh] = self.past[set];
                self.first[fresh] = cut;
                self.past[set] = cut;
            }
            for at in self.first[fresh]..self.past[fresh] {
                self.set_index[self.elements[at]] = fresh;
            }
            work.marked[set] = 0;
            work.marked[fresh] = 0;
            self.set_count += 1;
        }
    }
}

/// The block of each state.
pub fn blocks(count: usize, finals: &[usize], tails: &[usize], labels: &[usize], heads: &[usize]) -> Vec<usize> {
    let transitions = tails.len();
    let size = count.max(transitions) + 1;
    let mut work = Work {
        marked: vec![0; size],
        touched: Vec::new(),
    };
    let mut blocks = Partition::new(count);
    let mut reached = 0;
    for last in finals {
        let at = blocks.location[*last];
        if at >= reached {
            blocks.elements[at] = blocks.elements[reached];
            blocks.location[blocks.elements[at]] = at;
            blocks.elements[reached] = *last;
            blocks.location[*last] = reached;
            reached += 1;
        }
    }
    work.marked[0] = finals.len();
    work.touched.push(0);
    blocks.split(&mut work);
    if transitions == 0 {
        return blocks.set_index;
    }
    let mut cords = Partition::new(transitions);
    cords.elements.sort_by_key(|transition| labels[*transition]);
    cords.set_count = 0;
    work.marked[0] = 0;
    let mut label = labels[cords.elements[0]];
    for at in 0..transitions {
        let transition = cords.elements[at];
        if labels[transition] != label {
            label = labels[transition];
            cords.past[cords.set_count] = at;
            cords.set_count += 1;
            cords.first[cords.set_count] = at;
            work.marked[cords.set_count] = 0;
        }
        cords.set_index[transition] = cords.set_count;
        cords.location[transition] = at;
    }
    cords.past[cords.set_count] = transitions;
    cords.set_count += 1;
    let mut offset = vec![0usize; count + 1];
    for head in heads {
        offset[*head] += 1;
    }
    for state in 0..count {
        offset[state + 1] += offset[state];
    }
    let mut adjacent = vec![0usize; transitions];
    for transition in (0..transitions).rev() {
        offset[heads[transition]] -= 1;
        adjacent[offset[heads[transition]]] = transition;
    }
    let mut block = 1;
    let mut cord = 0;
    while cord < cords.set_count {
        for at in cords.first[cord]..cords.past[cord] {
            let tail = tails[cords.elements[at]];
            blocks.mark(&mut work, tail);
        }
        blocks.split(&mut work);
        while block < blocks.set_count {
            for at in blocks.first[block]..blocks.past[block] {
                let state = blocks.elements[at];
                for position in offset[state]..offset[state + 1] {
                    cords.mark(&mut work, adjacent[position]);
                }
            }
            cords.split(&mut work);
            block += 1;
        }
        cord += 1;
    }
    blocks.set_index
}
