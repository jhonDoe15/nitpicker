//! Whether Prettier surely keeps a YAML file as it is; no also stands for "only Prettier can tell". Only a strict block
//! style is judged: mappings and sequences indented by two, keys and scalars of one line, block scalars and comments on
//! lines of their own. Anything else, and a line that Prettier would break, is Prettier's.
mod line;
#[cfg(test)]
mod tests;

use super::options::DataLayout;
use line::{Line, Opens};
use yaml_rust2::YamlLoader;

#[derive(Default)]
struct Document {
    /// The indents that a line may return to, the innermost last.
    levels: Vec<usize>,
    /// What the line before allows below it.
    opens: Opens,
    /// The indent of the comments that wait for their line.
    comments: Option<usize>,
    /// The indent of the lines of a block scalar, or the indent of its header while none has been read.
    block: Option<(usize, bool)>,
    after_blank: bool,
}

impl Document {
    fn blank(&mut self) -> bool {
        let opened = self.block.is_some_and(|(_, has_lines)| !has_lines) || matches!(self.opens, Opens::Child(_));
        let kept = !self.after_blank && !opened && (!self.levels.is_empty() || self.comments.is_some());
        self.after_blank = true;
        kept
    }

    /// Whether the line belongs to the open block scalar, and whether it may.
    fn block_line(&mut self, indent: usize) -> Option<bool> {
        let (at, has_lines) = self.block?;
        let is_inside = if has_lines { indent >= at } else { indent > at };
        if !is_inside {
            self.block = None;
            return if has_lines { None } else { Some(false) };
        }
        self.block = Some((if has_lines { at } else { indent }, true));
        self.after_blank = false;
        Some(has_lines || indent == at + 2)
    }

    /// Moves to the level of a line, which opens one below a line that allows it.
    fn enter(&mut self, indent: usize) -> bool {
        match self.opens {
            Opens::Child(child) if indent == child => self.levels.push(indent),
            Opens::Sibling(item) if indent == item && self.levels.last() != Some(&indent) => self.levels.push(indent),
            _ => {
                while self.levels.last().is_some_and(|level| *level > indent) {
                    self.levels.pop();
                }
                if self.levels.is_empty() && indent == 0 {
                    self.levels.push(0);
                }
            }
        }
        self.levels.last() == Some(&indent)
    }

    fn content(&mut self, indent: usize, line: &Line) -> bool {
        let comments_fit = self.comments.take().is_none_or(|at| at == indent);
        let is_flat_list = line.is_item() && matches!(self.opens, Opens::Child(child) if indent + 2 == child);
        let fits = comments_fit && !is_flat_list && self.enter(indent);
        self.opens = line.opens(indent);
        self.block = line.block_header(indent).map(|at| (at, false));
        self.after_blank = false;
        fits
    }

    fn read(&mut self, text: &str, layout: &DataLayout) -> bool {
        if text.is_empty() {
            return self.blank();
        }
        let rest = text.trim_start_matches(' ');
        let indent = text.len() - rest.len();
        if text.ends_with(' ') {
            return false;
        }
        if let Some(fits) = self.block_line(indent) {
            return fits;
        }
        if rest.starts_with('#') {
            let fits = self.comments.is_none_or(|at| at == indent);
            self.comments = Some(indent);
            self.after_blank = false;
            return fits;
        }
        indent % 2 == 0
            && line::parsed(rest, layout.single_quote).is_some_and(|line| {
                (!line.breaks_when_long() || text.is_ascii() && text.len() <= layout.width)
                    && self.content(indent, &line)
            })
    }
}

fn is_block_style(text: &str, layout: &DataLayout) -> bool {
    let Some(body) = text.strip_suffix('\n') else {
        return false;
    };
    let mut document = Document::default();
    !body.is_empty()
        && !body.ends_with('\n')
        && !body.contains(['\t', '\r'])
        && body.split('\n').all(|line| document.read(line, layout))
        && document.comments.is_none()
        && document.block.is_none_or(|(_, has_lines)| has_lines)
}

pub fn is_settled(text: &str, layout: &DataLayout) -> bool {
    layout.is_plain && is_block_style(text, layout) && YamlLoader::load_from_str(text).is_ok()
}
