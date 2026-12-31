//! The brackets of a definition's tokens as a tree.

#[derive(Clone, Copy)]
pub enum Item<'t> {
    Token(&'t str),
    /// The number of a group.
    Group(usize),
}

pub struct Group<'t> {
    pub open: &'t str,
    pub items: Vec<Item<'t>>,
    /// The tokens the group begins and ends with. One that is never closed ends where the group around it does.
    pub start: usize,
    pub end: usize,
}

pub struct Groups<'t>(Vec<Group<'t>>);

impl<'t> Groups<'t> {
    pub fn of(tokens: &'t [String]) -> Groups<'t> {
        let whole = Group {
            open: "",
            items: Vec::new(),
            start: 0,
            end: tokens.len(),
        };
        let mut groups = vec![whole];
        let mut around = Vec::new();
        let mut current = 0;
        for (index, token) in tokens.iter().enumerate() {
            match token.as_str() {
                open @ ("(" | "[" | "{") => {
                    let number = groups.len();
                    let end = groups[current].end;
                    groups[current].items.push(Item::Group(number));
                    groups.push(Group {
                        open,
                        items: Vec::new(),
                        start: index,
                        end,
                    });
                    around.push(current);
                    current = number;
                }
                ")" | "]" | "}" if !around.is_empty() => {
                    groups[current].end = index;
                    current = around.pop().expect("a group around");
                }
                other => groups[current].items.push(Item::Token(other)),
            }
        }
        Groups(groups)
    }

    pub fn whole(&self) -> &Group<'t> {
        &self.0[0]
    }

    /// The group an item stands for, when it opens with `open`.
    pub fn opened(&self, item: Option<&Item>, open: &str) -> Option<&Group<'t>> {
        match item {
            Some(Item::Group(number)) => Some(&self.0[*number]).filter(|group| group.open == open),
            _ => None,
        }
    }

    pub fn open_of(&self, number: usize) -> &'t str {
        self.0[number].open
    }

    /// The items between the commas, without those inside `<...>`.
    pub fn entries<'g>(&self, group: &'g Group<'t>) -> Vec<Vec<&'g Item<'t>>> {
        let mut split = vec![Vec::new()];
        let mut angles = 0_usize;
        for item in &group.items {
            match item {
                Item::Token("<") => angles += 1,
                Item::Token(">") => angles = angles.saturating_sub(1),
                _ => {}
            }
            if angles == 0 && matches!(item, Item::Token(",")) {
                split.push(Vec::new());
            } else {
                split.last_mut().expect("an entry").push(item);
            }
        }
        split.retain(|items| !items.is_empty());
        split
    }
}
