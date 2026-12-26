//! The functions of `engine/wit/rule.wit` a plugin can import, each answered from the file being checked.
use super::super::host::{Answer, Tree};
use super::{
    Call, Host, SCANNED_NODE_FUEL, alloc, charge, enter, name_id, name_text, names_at, node, offered, put_text,
    ret_list, ret_option, ret_option_text, ret_text, text, words, write,
};
use wasmi::{Engine, Error, Linker};

/// What a plugin asks about names and about one node.
fn names(linker: &mut Linker<Host>, tree: &str) -> Result<(), Error> {
    linker.func_wrap(
        tree,
        "name-of",
        |mut caller: Call, at: i32, len: i32| -> Result<i32, Error> {
            enter(&mut caller)?;
            let text = text(&mut caller, at, len)?;
            Ok(name_id(&mut caller, &text)? as i32)
        },
    )?;
    linker.func_wrap(
        tree,
        "name-text",
        |mut caller: Call, id: i32, out: i32| -> Result<(), Error> {
            enter(&mut caller)?;
            let text = name_text(&caller, id)?;
            ret_text(&mut caller, out, &text)
        },
    )?;
    linker.func_wrap(tree, "kind", |mut caller: Call, at: i32| -> Result<i32, Error> {
        enter(&mut caller)?;
        let kind = node(offered(&caller)?.tree.kind(at as u32), at)?;
        Ok(name_id(&mut caller, kind)? as i32)
    })?;
    linker.func_wrap(tree, "is-named", |mut caller: Call, at: i32| -> Result<i32, Error> {
        enter(&mut caller)?;
        node(offered(&caller)?.tree.kind(at as u32), at).map(|kind| i32::from(!kind.is_empty()))
    })?;
    linker.func_wrap(
        tree,
        "attribute",
        |mut caller: Call, at: i32, key: i32, out: i32| -> Result<(), Error> {
            enter(&mut caller)?;
            let key = name_text(&caller, key)?;
            let value = node(offered(&caller)?.tree.attribute(at as u32, &key), at)?;
            ret_option_text(&mut caller, out, value.as_deref())
        },
    )?;
    Ok(())
}

/// Where a node is and what it says.
fn places(linker: &mut Linker<Host>, tree: &str) -> Result<(), Error> {
    linker.func_wrap(
        tree,
        "place",
        |mut caller: Call, at: i32, out: i32| -> Result<(), Error> {
            enter(&mut caller)?;
            let span = node(offered(&caller)?.span(at as u32), at)?;
            charge(&mut caller, (span.column + span.end_column) as usize)?;
            write(
                &mut caller,
                out,
                &words(&[
                    span.start,
                    span.end,
                    span.line,
                    span.column,
                    span.end_line,
                    span.end_column,
                ]),
            )
        },
    )?;
    linker.func_wrap(
        tree,
        "text",
        |mut caller: Call, at: i32, out: i32| -> Result<(), Error> {
            enter(&mut caller)?;
            let text = node(offered(&caller)?.text(at as u32), at)?;
            ret_text(&mut caller, out, text)
        },
    )?;
    Ok(())
}

/// The nodes above, below and beside a node.
fn relatives(linker: &mut Linker<Host>, tree: &str) -> Result<(), Error> {
    linker.func_wrap(
        tree,
        "parent",
        |mut caller: Call, at: i32, out: i32| -> Result<(), Error> {
            enter(&mut caller)?;
            let parent = node(offered(&caller)?.tree.parent(at as u32), at)?;
            ret_option(&mut caller, out, parent)
        },
    )?;
    linker.func_wrap(
        tree,
        "children",
        |mut caller: Call, at: i32, out: i32| -> Result<(), Error> {
            enter(&mut caller)?;
            let children = node(offered(&caller)?.tree.children(at as u32), at)?;
            charge(&mut caller, children.len())?;
            ret_list(&mut caller, out, &children)
        },
    )?;
    for (name, step) in [("next-sibling", 1), ("previous-sibling", -1)] {
        linker.func_wrap(
            tree,
            name,
            move |mut caller: Call, at: i32, out: i32| -> Result<(), Error> {
                enter(&mut caller)?;
                let (sibling, siblings) = node(offered(&caller)?.sibling(at as u32, step), at)?;
                charge(&mut caller, siblings)?;
                ret_option(&mut caller, out, sibling)
            },
        )?;
    }
    linker.func_wrap(
        tree,
        "descendants",
        |mut caller: Call,
         at: i32,
         kinds: i32,
         kinds_len: i32,
         stop: i32,
         stop_len: i32,
         out: i32|
         -> Result<(), Error> {
            enter(&mut caller)?;
            let (kinds, stop) = (
                names_at(&mut caller, kinds, kinds_len)?,
                names_at(&mut caller, stop, stop_len)?,
            );
            let (found, scanned) = node(offered(&caller)?.tree.descendants(at as u32, &kinds, &stop), at)?;
            charge(&mut caller, scanned.saturating_mul(SCANNED_NODE_FUEL))?;
            let pairs = found
                .into_iter()
                .map(|(child, kind)| Ok([child, name_id(&mut caller, kind)?]))
                .collect::<Result<Vec<[u32; 2]>, Error>>()?
                .concat();
            let at = alloc(&mut caller, &words(&pairs), 4)? as u32;
            write(&mut caller, out, &words(&[at, (pairs.len() / 2) as u32]))
        },
    )?;
    Ok(())
}

/// The fields of a node.
fn fields(linker: &mut Linker<Host>, tree: &str) -> Result<(), Error> {
    linker.func_wrap(
        tree,
        "child",
        |mut caller: Call, at: i32, field: i32, out: i32| -> Result<(), Error> {
            enter(&mut caller)?;
            let field = name_text(&caller, field)?;
            let found = node(offered(&caller)?.tree.field(at as u32, &field), at)?;
            charge(&mut caller, found.len())?;
            ret_option(&mut caller, out, found.first().copied().filter(|_| found.len() == 1))
        },
    )?;
    linker.func_wrap(
        tree,
        "field",
        |mut caller: Call, at: i32, field: i32, out: i32| -> Result<(), Error> {
            enter(&mut caller)?;
            let field = name_text(&caller, field)?;
            let found = node(offered(&caller)?.tree.field(at as u32, &field), at)?;
            charge(&mut caller, found.len())?;
            ret_list(&mut caller, out, &found)
        },
    )?;
    linker.func_wrap(
        tree,
        "fields",
        |mut caller: Call, at: i32, out: i32| -> Result<(), Error> {
            enter(&mut caller)?;
            let tree = offered(&caller)?.tree;
            let (fields, children) = (node(tree.fields(at as u32), at)?, node(tree.children(at as u32), at)?);
            charge(&mut caller, children.len())?;
            let ids = fields
                .iter()
                .map(|field| name_id(&mut caller, field))
                .collect::<Result<Vec<u32>, Error>>()?;
            ret_list(&mut caller, out, &ids)
        },
    )?;
    linker.func_wrap(
        tree,
        "field-of",
        |mut caller: Call, at: i32, out: i32| -> Result<(), Error> {
            enter(&mut caller)?;
            let (field, siblings) = node(offered(&caller)?.field_of(at as u32), at)?;
            charge(&mut caller, siblings)?;
            let id = field.map(|field| name_id(&mut caller, &field)).transpose()?;
            ret_option(&mut caller, out, id)
        },
    )?;
    Ok(())
}

fn source(linker: &mut Linker<Host>, source: &str) -> Result<(), Error> {
    linker.func_wrap(source, "path", |mut caller: Call, out: i32| -> Result<(), Error> {
        enter(&mut caller)?;
        let path = offered(&caller)?.tree.path();
        ret_text(&mut caller, out, path)
    })?;
    linker.func_wrap(source, "language", |mut caller: Call, out: i32| -> Result<(), Error> {
        enter(&mut caller)?;
        let language = offered(&caller)?.tree.language();
        ret_text(&mut caller, out, language)
    })?;
    linker.func_wrap(
        source,
        "line",
        |mut caller: Call, number: i32, out: i32| -> Result<(), Error> {
            enter(&mut caller)?;
            let offered = offered(&caller)?;
            let line = offered.lines.line(offered.tree.source(), number as u32);
            ret_option_text(&mut caller, out, line)
        },
    )?;
    linker.func_wrap(
        source,
        "capture",
        |mut caller: Call, at: i32, len: i32, out: i32| -> Result<(), Error> {
            enter(&mut caller)?;
            let name = text(&mut caller, at, len)?;
            let nodes = offered(&caller)?.capture(&name);
            ret_list(&mut caller, out, &nodes)
        },
    )?;
    Ok(())
}

fn typescript(linker: &mut Linker<Host>, typescript: &str) -> Result<(), Error> {
    linker.func_wrap(
        typescript,
        "imported-as",
        |mut caller: Call, at: i32, out: i32| -> Result<(), Error> {
            enter(&mut caller)?;
            let tree = offered(&caller)?.tree;
            node(tree.kind(at as u32), at)?;
            let Some((module, name)) = tree.imported_as(at as u32) else {
                return write(&mut caller, out, &words(&[0]));
            };
            let (module, name) = (put_text(&mut caller, &module)?, put_text(&mut caller, &name)?);
            write(&mut caller, out, &words(&[1, module.0, module.1, name.0, name.1]))
        },
    )?;
    linker.func_wrap(
        typescript,
        "declaration",
        |mut caller: Call, at: i32, out: i32| -> Result<(), Error> {
            enter(&mut caller)?;
            let tree = offered(&caller)?.tree;
            node(tree.kind(at as u32), at)?;
            ret_option(&mut caller, out, tree.declaration(at as u32))
        },
    )?;
    Ok(())
}

fn java(linker: &mut Linker<Host>, java: &str) -> Result<(), Error> {
    type Ask = fn(&dyn Tree, u32, &str) -> Option<Answer>;
    let asks: [(&str, Ask); 3] = [
        ("type-is", |tree, at, name| tree.type_is(at, name, true)),
        ("subtype-of", |tree, at, name| tree.type_is(at, name, false)),
        ("annotated", |tree, at, name| tree.annotated(at, name)),
    ];
    for (function, ask) in asks {
        linker.func_wrap(
            java,
            function,
            move |mut caller: Call, at: i32, name: i32, len: i32| -> Result<i32, Error> {
                enter(&mut caller)?;
                let name = text(&mut caller, name, len)?;
                node(ask(offered(&caller)?.tree, at as u32, &name), at).map(|answer| answer as i32)
            },
        )?;
    }
    Ok(())
}

/// Every host function of the interface under each version of it the plugin imports, and nothing else: no WASI,
/// so a plugin cannot reach files, the network, the clock or the environment.
pub fn linker(engine: &Engine, versions: &[String]) -> Result<Linker<Host>, Error> {
    let mut linker = Linker::new(engine);
    for version in versions {
        let space = |interface: &str| format!("nitpicker:rule/{interface}@{version}");
        let tree = space("tree");
        for functions in [names, places, relatives, fields] {
            functions(&mut linker, &tree)?;
        }
        source(&mut linker, &space("source"))?;
        typescript(&mut linker, &space("typescript"))?;
        java(&mut linker, &space("java"))?;
    }
    Ok(linker)
}
