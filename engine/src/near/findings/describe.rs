//! A finding as the JSON line that the caller reads.
use super::Prepared;
use super::align::{Hole, State};
use super::sha;
use crate::near::keys::{EXACT, key_of};
use crate::near::tree::{Node, Tree, compare_text, json_text, write_json};

pub(crate) struct Finding {
    pub(crate) identity: String,
    pub(crate) verdict: &'static str,
    pub(crate) units: [String; 2],
    pub(crate) template_hash: String,
    pub(crate) template: Tree,
    pub(crate) parameters: Vec<Hole>,
    pub(crate) renames: Vec<(Tree, Tree)>,
    pub(crate) shared: usize,
    pub(crate) rewritten: bool,
    pub(crate) run: Option<[(i64, i64); 2]>,
    pub(crate) proof: Option<&'static str>,
}

pub(super) struct Described<'s> {
    pub(super) verdict: &'static str,
    pub(super) pair: [&'s Prepared; 2],
    pub(super) state: &'s State,
    pub(super) template: &'s Tree,
    pub(super) run: Option<[(i64, i64); 2]>,
    pub(super) proof: Option<&'static str>,
}

fn write_pair(line: &mut String, left: &Node, right: &Node) {
    line.push_str("\"a\":");
    write_json(line, left);
    line.push_str(",\"b\":");
    write_json(line, right);
}

pub(super) fn describe(found: &Described) -> Finding {
    let [first, second] = found.pair;
    let template_hash = sha(&key_of(found.template, &EXACT));
    let mut ids = [first.id.as_str(), second.id.as_str()];
    ids.sort_by(|left, right| compare_text(left, right));
    let is_logic = found.proof == Some("logic");
    Finding {
        identity: format!("{}|{}|{template_hash}", ids[0], ids[1]),
        verdict: found.verdict,
        units: [first.id.clone(), second.id.clone()],
        template: found.template.clone(),
        parameters: if is_logic {
            Vec::new()
        } else {
            found.state.holes.clone()
        },
        renames: if is_logic {
            Vec::new()
        } else {
            found.state.renames.clone()
        },
        shared: found.state.shared,
        rewritten: found.proof.is_some()
            || ((first.rewritten || second.rewritten) && first.plain_key != second.plain_key),
        run: found.run,
        proof: found.proof,
        template_hash,
    }
}

impl Finding {
    /// The finding as one JSON line, as the caller reads it.
    pub(super) fn line(&self) -> String {
        let mut line = String::from("{\"verdict\":");
        json_text(&mut line, Some(self.verdict));
        line.push_str(",\"identity\":");
        json_text(&mut line, Some(&self.identity));
        line.push_str(",\"templateHash\":");
        json_text(&mut line, Some(&self.template_hash));
        line.push_str(",\"units\":[");
        json_text(&mut line, Some(&self.units[0]));
        line.push(',');
        json_text(&mut line, Some(&self.units[1]));
        line.push_str("],\"template\":");
        write_json(&mut line, &self.template);
        line.push_str(",\"parameters\":[");
        for (at, hole) in self.parameters.iter().enumerate() {
            let kind = if hole.is_type { "type" } else { "value" };
            let comma = if at > 0 { "," } else { "" };
            line.push_str(&format!(
                "{comma}{{\"kind\":\"{kind}\",\"deferred\":{},\"passable\":{},",
                hole.deferred, hole.passable
            ));
            write_pair(&mut line, &hole.left, &hole.right);
            line.push('}');
        }
        line.push_str("],\"renames\":[");
        for (at, (left, right)) in self.renames.iter().enumerate() {
            line.push_str(if at > 0 { ",{" } else { "{" });
            write_pair(&mut line, left, right);
            line.push('}');
        }
        line.push_str(&format!(
            "],\"sharedNodes\":{},\"rewritten\":{}",
            self.shared, self.rewritten
        ));
        if let Some([left, right]) = self.run {
            line.push_str(&format!(
                ",\"run\":[{{\"start\":{},\"end\":{}}},{{\"start\":{},\"end\":{}}}]",
                left.0, left.1, right.0, right.1
            ));
        }
        if let Some(proof) = self.proof {
            line.push_str(&format!(",\"proof\":\"{proof}\""));
        }
        line.push('}');
        line
    }
}
