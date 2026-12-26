//! The host functions of `engine/wit/rule.wit` on a core WebAssembly module, in the component model's canonical ABI:
//! the lowered form `wit-bindgen` gives a guest before any component wrapping. Strings and lists a function returns
//! are written into memory the guest hands out through its `cabi_realloc` export, which may not call back.
mod interface;

use super::host::{Names, Offered};
pub use interface::linker;
use wasmi::{Caller, Error, Memory, StoreLimits, TrapCode, TypedFunc};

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
