//! The host functions of `engine/wit/rule.wit` on a core WebAssembly module, in the component model's canonical ABI:
//! the lowered form `wit-bindgen` gives a guest before any component wrapping. Strings and lists a function returns
//! are written into memory the guest hands out through its `cabi_realloc` export, which may not call back.
use super::host::{Names, Offered};
use wasmi::{Caller, Engine, Error, Linker, Memory, StoreLimits, TrapCode, TypedFunc};

/// The longest string a plugin may pass to a host function.
const LONGEST_ARGUMENT: usize = 64 * 1024;
/// The fuel every host call costs; each byte or node it reads or writes costs one more, each node `descendants`
/// looks at 32.
const CALL_FUEL: u64 = 64;
const SCANNED_NODE_FUEL: usize = 32;

#[derive(Default)]
pub struct Host {
    pub(super) limits: StoreLimits,
    pub names: Names,
    pub(super) offered: Option<Offered<'static>>,
    pub(super) memory: Option<Memory>,
    pub(super) realloc: Option<TypedFunc<(i32, i32, i32, i32), i32>>,
    pub(super) in_realloc: bool,
}

type Call<'c> = Caller<'c, Host>;

fn trap(message: String) -> Error {
    Error::new(message)
}

/// Takes fuel for work done on the plugin's behalf, so a loop over host calls runs out like any other loop.
fn charge(caller: &mut Call, units: usize) -> Result<(), Error> {
    let left = caller.get_fuel()?;
    match left.checked_sub(units as u64) {
        Some(left) => caller.set_fuel(left),
        None => Err(Error::from(TrapCode::OutOfFuel)),
    }
}

/// Charges the call, and stops a plugin that calls the host from inside its own `cabi_realloc`.
fn enter(caller: &mut Call) -> Result<(), Error> {
    if caller.data().in_realloc {
        return Err(trap("cabi_realloc called a host function".into()));
    }
    charge(caller, CALL_FUEL as usize)
}

fn offered<'c>(caller: &'c Call) -> Result<&'c Offered<'static>, Error> {
    caller
        .data()
        .offered
        .as_ref()
        .ok_or_else(|| trap("a host function was called outside a check".into()))
}

fn node<T>(found: Option<T>, node: i32) -> Result<T, Error> {
    found.ok_or_else(|| trap(format!("no node {} in this file", node as u32)))
}

fn memory(caller: &Call) -> Result<Memory, Error> {
    caller
        .data()
        .memory
        .ok_or_else(|| trap("the plugin exports no memory".into()))
}

/// The bytes of a string or list argument, at most `LONGEST_ARGUMENT` of them.
fn argument(caller: &mut Call, at: i32, len: usize) -> Result<Vec<u8>, Error> {
    if len > LONGEST_ARGUMENT {
        return Err(trap(format!(
            "an argument of {len} bytes, longer than {LONGEST_ARGUMENT}"
        )));
    }
    charge(caller, len)?;
    let bytes = memory(caller)?
        .data(&*caller)
        .get(at as u32 as usize..(at as u32 as usize).saturating_add(len))
        .map(<[u8]>::to_vec);
    bytes.ok_or_else(|| trap("a pointer outside the plugin's memory".into()))
}

fn text(caller: &mut Call, at: i32, len: i32) -> Result<String, Error> {
    String::from_utf8(argument(caller, at, len as u32 as usize)?).map_err(|_| trap("a string that is not UTF-8".into()))
}

/// A `list<name>` argument as the texts of its names, each name charged for its length once.
fn names_at(caller: &mut Call, at: i32, len: i32) -> Result<std::collections::BTreeSet<String>, Error> {
    let bytes = argument(caller, at, (len as u32 as usize).saturating_mul(4))?;
    let ids: std::collections::BTreeSet<i32> = bytes
        .chunks(4)
        .map(|word| i32::from_le_bytes([word[0], word[1], word[2], word[3]]))
        .collect();
    let names = ids
        .into_iter()
        .map(|id| name_text(caller, id))
        .collect::<Result<std::collections::BTreeSet<String>, Error>>()?;
    charge(caller, names.iter().map(String::len).sum()).map(|()| names)
}

fn write(caller: &mut Call, at: i32, bytes: &[u8]) -> Result<(), Error> {
    memory(caller)?
        .write(caller, at as u32 as usize, bytes)
        .map_err(|_| trap("a pointer outside the plugin's memory".into()))
}

fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_le_bytes()).collect()
}

fn alloc(caller: &mut Call, bytes: &[u8], align: i32) -> Result<i32, Error> {
    if bytes.is_empty() {
        return Ok(align);
    }
    charge(caller, bytes.len())?;
    let realloc = caller
        .data()
        .realloc
        .ok_or_else(|| trap("the plugin exports no cabi_realloc".into()))?;
    caller.data_mut().in_realloc = true;
    let at = realloc.call(&mut *caller, (0, 0, align, bytes.len() as i32));
    caller.data_mut().in_realloc = false;
    let at = at?;
    write(caller, at, bytes).map(|()| at)
}

fn put_text(caller: &mut Call, text: &str) -> Result<(u32, u32), Error> {
    Ok((alloc(caller, text.as_bytes(), 1)? as u32, text.len() as u32))
}

fn ret_text(caller: &mut Call, out: i32, value: &str) -> Result<(), Error> {
    let (at, len) = put_text(caller, value)?;
    write(caller, out, &words(&[at, len]))
}

fn ret_list(caller: &mut Call, out: i32, values: &[u32]) -> Result<(), Error> {
    let at = alloc(caller, &words(values), 4)? as u32;
    write(caller, out, &words(&[at, values.len() as u32]))
}

fn ret_option(caller: &mut Call, out: i32, value: Option<u32>) -> Result<(), Error> {
    write(
        caller,
        out,
        &words(&[u32::from(value.is_some()), value.unwrap_or_default()]),
    )
}

fn ret_option_text(caller: &mut Call, out: i32, value: Option<&str>) -> Result<(), Error> {
    let (at, len) = value.map_or(Ok((0, 0)), |value| put_text(caller, value))?;
    write(caller, out, &words(&[u32::from(value.is_some()), at, len]))
}

fn name_id(caller: &mut Call, text: &str) -> Result<u32, Error> {
    caller
        .data_mut()
        .names
        .id(text)
        .ok_or_else(|| trap("the plugin asked for too many different names".into()))
}

fn name_text(caller: &Call, id: i32) -> Result<String, Error> {
    caller
        .data()
        .names
        .text(id as u32)
        .map(str::to_string)
        .ok_or_else(|| trap(format!("no name {}", id as u32)))
}

fn tree(linker: &mut Linker<Host>, tree: &str) -> Result<(), Error> {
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
    linker.func_wrap(tree, "is-named", |mut caller: Call, at: i32| -> Result<i32, Error> {
        enter(&mut caller)?;
        node(offered(&caller)?.tree.kind(at as u32), at).map(|kind| i32::from(!kind.is_empty()))
    })?;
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

fn semantics(linker: &mut Linker<Host>, typescript: &str, java: &str) -> Result<(), Error> {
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
    type Ask = fn(&dyn super::host::Tree, u32, &str) -> Option<super::host::Answer>;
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
        tree(&mut linker, &space("tree"))?;
        source(&mut linker, &space("source"))?;
        semantics(&mut linker, &space("typescript"), &space("java"))?;
    }
    Ok(linker)
}
