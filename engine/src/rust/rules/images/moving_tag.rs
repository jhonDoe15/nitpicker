//! `no-moving-image-in-tests` (#4973): a test asks testcontainers for the `latest` tag of a published image, so
//! the registry decides which version runs. The tag is a required argument of `GenericImage::new` and every module
//! image pins one, so only a written `latest` moves. The Rust form of the TypeScript rule and of
//! `pmd/MovingImageInTest`.
use crate::container_images::unpinned;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{View, arguments, callee, in_test, in_test_folder, receiver, report};

/// The rule id, as `rust-rules/<id>` names it.
pub const ID: &str = "no-moving-image-in-tests";

const MESSAGE: &str = "This test starts the latest tag of a container image, so the registry decides which version runs, and the same commit starts passing or failing when a new one is published. Name the version you test against, such as \"17.2\".";

const MODULES: &str = "testcontainers_modules";
const LIBRARIES: [&str; 2] = ["testcontainers", MODULES];
/// Types that hold an image given to them, which may be one the project builds.
const WRAPPERS: [&str; 2] = ["ContainerRequest", "RunnableImage"];

/// Reports published images started at the tag `latest`.
pub struct MovingImage;

/// The name an image ends up with after a chain of builder calls.
enum Name<'f> {
    /// The one its module gives it.
    Module,
    /// A written one, when the file shows its text.
    Written(Option<&'f str>),
}

/// An image a chain of builder calls describes: the last name and the last tag win.
struct Image<'f> {
    name: Name<'f>,
    tag: Option<u32>,
}

/// The text of a string literal, or of the one constant of the file a name reads.
fn text_of<'f>(view: &View<'f>, node: u32) -> Option<&'f str> {
    let literal = |node: u32| {
        let text = (view.kind(node) == "string_literal").then(|| view.text(node))?;
        text.strip_prefix('"')?.strip_suffix('"')
    };
    if view.kind(node) != "identifier" {
        return literal(node);
    }
    let name = view.text(node);
    let mut declared = view.all().filter(|item| {
        matches!(
            view.kind(*item),
            "const_item" | "static_item" | "let_declaration" | "parameter"
        ) && view
            .field(*item, "name")
            .or_else(|| view.field(*item, "pattern"))
            .is_some_and(|at| view.text(at) == name)
    });
    let item = declared
        .next()
        .filter(|item| matches!(view.kind(*item), "const_item" | "static_item"))?;
    declared
        .next()
        .is_none()
        .then(|| view.field(item, "value").and_then(literal))?
}

/// Whether the path names an item of one of the crates, written in full or imported by a `use` of the file.
fn from_crate(view: &View, path: &str, crates: &[&str]) -> bool {
    let mut parts = path.split("::").map(str::trim);
    let first = parts.next().unwrap_or_default();
    if crates.contains(&first) {
        return true;
    }
    view.all()
        .filter(|node| view.kind(*node) == "use_declaration")
        .any(|node| {
            let used = view
                .text(node)
                .trim_start_matches("pub ")
                .trim_start_matches("use ")
                .trim_start_matches("::");
            let library = used
                .split("::")
                .next()
                .is_some_and(|root| crates.contains(&root.trim()));
            library
                && used
                    .split(|letter: char| !letter.is_alphanumeric() && letter != '_')
                    .any(|word| word == first)
        })
}

/// The type path a chain starts from, `GenericImage` of `GenericImage::new(..)`; a variable is no type.
fn type_path<'f>(view: &View<'f>, root: u32) -> Option<&'f str> {
    let path = match view.kind(root) {
        "call_expression" => view
            .field(root, "function")
            .and_then(|function| view.field(function, "path")),
        "identifier" | "scoped_identifier" => Some(root),
        _ => None,
    }?;
    let text = view.text(path);
    text.rsplit("::")
        .next()?
        .starts_with(char::is_uppercase)
        .then_some(text)
}

/// The calls of a chain from the inside out, and the call or value it starts from.
fn links(view: &View, outermost: u32) -> (u32, Vec<u32>) {
    let mut calls = Vec::new();
    let mut root = outermost;
    while let Some(on) = (view.kind(root) == "call_expression")
        .then(|| receiver(view, root))
        .flatten()
    {
        calls.push(root);
        root = on;
    }
    calls.reverse();
    (root, calls)
}

/// The image a chain starts from, when testcontainers or one of its modules defines it.
fn started<'f>(view: &View<'f>, root: u32) -> Option<Image<'f>> {
    let path = type_path(view, root).filter(|path| from_crate(view, path, &LIBRARIES))?;
    let built = path.rsplit("::").next().unwrap_or(path);
    if built != "GenericImage" {
        let module = !WRAPPERS.contains(&built) && from_crate(view, path, &[MODULES]);
        return module.then_some(Image {
            name: Name::Module,
            tag: None,
        });
    }
    match arguments(view, root)[..] {
        [name, tag] if callee(view, root) == Some("new") => Some(Image {
            name: Name::Written(text_of(view, name)),
            tag: Some(tag),
        }),
        _ => None,
    }
}

/// The image a whole chain describes.
fn described<'f>(view: &View<'f>, outermost: u32) -> Option<Image<'f>> {
    let (root, calls) = links(view, outermost);
    let mut image = started(view, root)?;
    for call in calls {
        let given = arguments(view, call).first().copied();
        match callee(view, call) {
            Some("with_tag") => image.tag = given,
            Some("with_name") => image.name = Name::Written(given.and_then(|name| text_of(view, name))),
            Some("with_digest") => image.tag = None,
            _ => {}
        }
    }
    Some(image)
}

/// The tag that makes the image move: `latest`, on a name a registry publishes.
fn moving_tag(view: &View, image: &Image) -> Option<u32> {
    let published = match image.name {
        Name::Module => true,
        Name::Written(name) => name.is_some_and(unpinned),
    };
    image
        .tag
        .filter(|tag| published && text_of(view, *tag) == Some("latest"))
}

/// Whether the call is the last of its chain and no function gets the image together with other values, such as
/// the tag to use instead.
fn ends_chain(view: &View, call: u32) -> bool {
    view.parent(call).is_none_or(|outer| match view.kind(outer) {
        "field_expression" => false,
        "arguments" => view.parent(outer).is_none_or(|user| arguments(view, user).len() == 1),
        _ => true,
    })
}

/// Whether the file retags or renames a value it kept in a variable, which may be any image it built.
fn changes_kept_images(view: &View) -> bool {
    view.all().any(|call| {
        view.kind(call) == "call_expression"
            && matches!(callee(view, call), Some("with_tag" | "with_name"))
            && type_path(view, links(view, call).0).is_none()
    })
}

impl crate::engine::FileRule for MovingImage {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if !file.text.contains("testcontainers") || !file.text.contains("\"latest\"") {
            return;
        }
        let view = View::of(file);
        if changes_kept_images(&view) {
            return;
        }
        let test_file = in_test_folder(&file.path);
        let tested = |node: u32| test_file || in_test(&view, node);
        for call in view
            .all()
            .filter(|node| view.kind(*node) == "call_expression" && tested(*node))
        {
            let image = ends_chain(&view, call).then(|| described(&view, call)).flatten();
            if let Some(tag) = image.and_then(|image| moving_tag(&view, &image)) {
                report(&view, tag, ID, MESSAGE.to_string(), out);
            }
        }
    }
}
