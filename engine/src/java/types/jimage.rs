//! The class files of a JDK's `lib/modules` file, the image a JDK keeps its own modules in, for a JDK without `jmods`.
//!
//! The file starts with seven 32-bit numbers in the byte order its first one, `0xCAFEDADA`, gives: that magic, the
//! version (major in the upper half), flags, the resource count, the table length, the size of the locations and the
//! size of the strings. Then come a table of that length the lookup uses, a table of that length of offsets into the
//! locations, one per resource, the locations, the strings, and the resources. A location is a list of attributes,
//! each one byte `kind << 3 | (length - 1)` followed by `length` bytes of its value, most significant first, ended by
//! kind 0. Kinds 1 to 4 are offsets into the strings of the module, the folder, the base name and the extension; 5 is
//! the offset of the content after the index, 6 its compressed size (0 when it is stored as is) and 7 its size.
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

const MAGIC: u32 = 0xCAFE_DADA;
const HEADER: usize = 28;

/// An open image: resources are read on demand.
pub struct Image {
    file: Mutex<std::fs::File>,
    /// Where the resources start: after the header, both tables, the locations and the strings.
    resources: u64,
    length: u64,
}

/// A readable image with its class files.
pub struct Opened {
    pub image: Arc<Image>,
    pub entries: Vec<Entry>,
}

/// A class file of the image: its name with `/`, and where its bytes are.
pub struct Entry {
    pub name: String,
    pub offset: u64,
    pub size: u64,
}

impl Image {
    pub fn read(&self, offset: u64, size: u64) -> Option<Vec<u8>> {
        let start = self.resources.checked_add(offset)?;
        if start.checked_add(size)? > self.length {
            return None;
        }
        let mut file = self.file.lock().ok()?;
        file.seek(SeekFrom::Start(start)).ok()?;
        let mut bytes = vec![0; usize::try_from(size).ok()?];
        file.read_exact(&mut bytes).ok()?;
        Some(bytes)
    }
}

fn number(bytes: &[u8], at: usize, big: bool) -> Option<u32> {
    let four: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
    Some(if big {
        u32::from_be_bytes(four)
    } else {
        u32::from_le_bytes(four)
    })
}

fn text(strings: &[u8], at: u64) -> Option<&str> {
    let rest = strings.get(usize::try_from(at).ok()?..)?;
    let end = rest.iter().position(|byte| *byte == 0)?;
    std::str::from_utf8(&rest[..end]).ok()
}

/// The attributes of the location at `at`, by kind.
fn attributes(locations: &[u8], at: usize) -> Option<[u64; 8]> {
    let mut found = [0u64; 8];
    let mut at = at;
    loop {
        let head = *locations.get(at)?;
        let kind = usize::from(head >> 3);
        if kind == 0 {
            return Some(found);
        }
        let length = usize::from(head & 7) + 1;
        let value = locations
            .get(at + 1..at + 1 + length)?
            .iter()
            .fold(0u64, |sum, byte| sum << 8 | u64::from(*byte));
        *found.get_mut(kind)? = value;
        at += 1 + length;
    }
}

/// The image and its class files, `module-info` left out, read once per file. None when the file is no image of
/// version 1, is cut short, or when a class file is compressed, which needs the decompressors of the tool that wrote
/// it.
pub fn classes(path: &Path) -> Option<Arc<Opened>> {
    static OPENED: OnceLock<Mutex<HashMap<PathBuf, Option<Arc<Opened>>>>> = OnceLock::new();
    let mut opened = OPENED.get_or_init(Mutex::default).lock().ok()?;
    opened
        .entry(path.to_path_buf())
        .or_insert_with(|| open(path).map(Arc::new))
        .clone()
}

fn open(path: &Path) -> Option<Opened> {
    let mut file = std::fs::File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    let mut header = [0u8; HEADER];
    file.read_exact(&mut header).ok()?;
    let big = number(&header, 0, true)? == MAGIC;
    if !big && number(&header, 0, false)? != MAGIC {
        return None;
    }
    let field = |at: usize| number(&header, at * 4, big).and_then(|value| usize::try_from(value).ok());
    let (version, table, located, stringed) = (field(1)?, field(4)?, field(5)?, field(6)?);
    if version >> 16 != 1 {
        return None;
    }
    let tables = table.checked_mul(8)?;
    let indexed = tables.checked_add(located)?.checked_add(stringed)?;
    if u64::try_from(HEADER.checked_add(indexed)?).ok()? > length {
        return None;
    }
    let mut index = vec![0u8; indexed];
    file.read_exact(&mut index).ok()?;
    let locations = &index[tables..tables + located];
    let strings = &index[tables + located..];
    let slots = (0..table).map(|slot| number(&index, (table + slot) * 4, big));
    let found = slots.map(|at| entry(locations, strings, usize::try_from(at?).ok()?));
    let entries: Vec<Option<Entry>> = found.collect::<Option<_>>()?;
    let resources = u64::try_from(HEADER + index.len()).ok()?;
    Some(Opened {
        image: Arc::new(Image {
            file: Mutex::new(file),
            resources,
            length,
        }),
        entries: entries.into_iter().flatten().collect(),
    })
}

/// The class at a place of the location table: nothing inside when it is another file, nothing at all when the image
/// cannot be read here.
fn entry(locations: &[u8], strings: &[u8], at: usize) -> Option<Option<Entry>> {
    let found = attributes(locations, at)?;
    if text(strings, found[4])? != "class" {
        return Some(None);
    }
    let (folder, base) = (text(strings, found[2])?, text(strings, found[3])?);
    if base == "module-info" {
        return Some(None);
    }
    if found[6] != 0 {
        return None;
    }
    let name = if folder.is_empty() {
        base.to_string()
    } else {
        format!("{folder}/{base}")
    };
    Some(Some(Entry {
        name,
        offset: found[5],
        size: found[7],
    }))
}

#[cfg(test)]
mod tests {
    use super::super::classfile::dotted;
    use super::super::index::TypeIndex;
    use std::path::PathBuf;

    /// Classes jlink writes or rewrites while it builds the image; the `jmods` hold other forms of them, or none.
    const LINKED: &[&str] = &["java.lang.invoke.", "jdk.internal.module.SystemModules"];

    fn jdk() -> PathBuf {
        PathBuf::from(
            crate::engine::settings::text("--jdk")
                .map(String::from)
                .or_else(|| std::env::var("JAVA_HOME").ok())
                .expect("a JDK"),
        )
    }

    #[test]
    fn the_image_gives_the_classes_and_members_the_jmods_give() {
        let home = jdk();
        let Ok(folder) = std::fs::read_dir(home.join("jmods")) else {
            return;
        };
        let mut jmods: Vec<PathBuf> = folder.flatten().map(|entry| entry.path()).collect();
        jmods.sort();
        let image = home.join("lib").join("modules");
        let opened = super::classes(&image).expect("a readable image");
        let entries = &opened.entries;
        let mut from_jmods = TypeIndex::default();
        from_jmods.load_jdk(&jmods);
        let mut from_image = TypeIndex::default();
        from_image.load_jdk(&[image]);
        assert!(from_image.binary_classes() >= from_jmods.binary_classes());
        let mut compared = 0;
        for name in entries.iter().map(|entry| dotted(&entry.name)) {
            let linked = LINKED.iter().any(|prefix| name.starts_with(prefix));
            match (from_jmods.get(&name), from_image.get(&name)) {
                (Some(left), Some(right)) if !linked => {
                    assert_eq!(format!("{left:?}"), format!("{right:?}"), "{name}");
                    compared += 1;
                }
                (None, Some(_)) => assert!(linked, "only in the image: {name}"),
                _ => {}
            }
        }
        assert!(compared > 20_000, "{compared}");
    }

    fn refused(name: &str, bytes: &[u8]) -> bool {
        let file = std::env::temp_dir().join(format!("nitpicker-engine-{name}-{}", std::process::id()));
        std::fs::write(&file, bytes).expect("file");
        let refused = super::open(&file).is_none();
        let _ = std::fs::remove_file(&file);
        refused
    }

    fn header(big: bool, table: u32, located: u32, stringed: u32) -> Vec<u8> {
        [super::MAGIC, 1 << 16, 0, table, table, located, stringed]
            .iter()
            .flat_map(|value| if big { value.to_be_bytes() } else { value.to_le_bytes() })
            .collect()
    }

    #[test]
    fn a_file_that_is_no_image_is_refused() {
        assert!(refused(
            "not-an-image",
            b"PK\x03\x04 not an image at all, only some bytes"
        ));
        assert!(refused("short-header", &header(false, 1, 0, 0)[..20]));
    }

    #[test]
    fn an_image_whose_index_runs_past_its_end_is_refused() {
        for big in [false, true] {
            assert!(refused("huge-index", &header(big, u32::MAX, u32::MAX, u32::MAX)));
            let mut cut = header(big, 2, 16, 16);
            cut.extend([0u8; 20]);
            assert!(refused("cut-index", &cut));
        }
    }

    #[test]
    fn an_empty_image_in_either_byte_order_is_read() {
        for big in [false, true] {
            let file = std::env::temp_dir().join(format!("nitpicker-engine-empty-image-{big}-{}", std::process::id()));
            std::fs::write(&file, header(big, 0, 0, 0)).expect("file");
            let opened = super::open(&file).expect("an image");
            assert!(opened.entries.is_empty());
            assert!(opened.image.read(0, 1).is_none());
            let _ = std::fs::remove_file(&file);
        }
    }
}
