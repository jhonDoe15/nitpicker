//! The trees of the program's files in the form the rules read, made once for every session of the call.
use crate::typescript::types::nodes::NodeTable;
use rustc_hash::FxHashMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use tsrs_api_codec::NodeIndexTable;
use tsrs_ast::{Node, SourceFile};
use tsrs_core::P;

/// Bytes of node tables kept for sessions that may still ask for them. A table a session holds is never dropped.
const KEPT_BYTES: usize = 256 << 20;

/// One file: the numbers the compiler gives its nodes, and the table the rules walk, each made when first asked for.
pub struct Tree {
    file: P<SourceFile>,
    id: u64,
    numbers: OnceLock<NodeIndexTable>,
    table: Mutex<Option<Arc<NodeTable>>>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Tree {
    fn numbers(&self) -> &NodeIndexTable {
        self.numbers
            .get_or_init(|| tsrs_api_codec::build_node_index_table(self.file.as_node().as_source_file()))
    }

    pub fn node(&self, index: u32) -> Option<P<Node>> {
        self.numbers().node(index)
    }

    /// The name of a node of this file: `index.kind.#file.path`.
    pub fn handle(&self, node: P<Node>) -> String {
        let (index, kind) = (self.numbers().get_index(node), node.kind() as u32);
        format!("{index}.{kind}.#{}.{}", self.id, self.file.path().as_str())
    }

    fn encoded(&self) -> Result<NodeTable, String> {
        let (mut bytes, numbers) = tsrs_api_codec::encode_source_file(self.file.as_node().as_source_file())
            .map_err(|error| format!("the compiler's tree has no table: {error}"))?;
        let _ = self.numbers.set(numbers);
        tsrs_api_codec::set_source_file_id(&mut bytes, self.id);
        NodeTable::read(bytes)
    }
}

#[derive(Default)]
struct Held {
    files: FxHashMap<u64, Arc<Tree>>,
    bytes: usize,
}

#[derive(Default)]
pub struct Trees(Mutex<Held>);

impl Trees {
    pub fn of(&self, file: P<SourceFile>) -> Arc<Tree> {
        let id = tsrs_ast::get_node_id(file.as_node()).0;
        let made = || {
            Arc::new(Tree {
                file,
                id,
                numbers: OnceLock::new(),
                table: Mutex::new(None),
            })
        };
        Arc::clone(locked(&self.0).files.entry(id).or_insert_with(made))
    }

    pub fn table(&self, tree: &Tree) -> Result<Arc<NodeTable>, String> {
        let mut kept = locked(&tree.table);
        if let Some(table) = kept.as_ref() {
            return Ok(Arc::clone(table));
        }
        let table = Arc::new(tree.encoded()?);
        *kept = Some(Arc::clone(&table));
        drop(kept);
        self.count(table.size());
        Ok(table)
    }

    /// Drops the tables no session holds once there are too many bytes of them.
    fn count(&self, added: usize) {
        let mut held = locked(&self.0);
        held.bytes += added;
        if held.bytes <= KEPT_BYTES {
            return;
        }
        held.bytes = 0;
        let trees: Vec<Arc<Tree>> = held.files.values().cloned().collect();
        for tree in trees {
            let Ok(mut table) = tree.table.try_lock() else {
                continue;
            };
            table.take_if(|table| Arc::strong_count(table) == 1);
            held.bytes += table.as_ref().map_or(0, |table| table.size());
        }
    }
}
