//! Java context facts: when a piece of code runs (set-up, start-up, shutdown, a scheduler tick, a message, a request,
//! a health probe) and, for a field, whether only set-up code writes it. Every rule front-end asks these questions
//! here instead of keeping its own list of annotations and method names: the engine's own rules through this
//! module, the XPath rules through the `nitpicker:` functions (`pmd/xpath/facts/`, described in `README.md`).
//! `units.rs` fills the language-neutral code model (`crate::context`) from a Java file.
pub mod concepts;
pub mod lifecycle;
mod members;
pub mod role;
mod shapes;
pub mod units;

/// A moment at which framework code runs a method.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Moment {
    /// Once, while the container builds the object, before anyone else can see it: constructors and initializers,
    /// injection methods, `@Bean` methods and the lifecycle callbacks.
    Init,
    /// The part of `Init` that runs once per instance: constructors, instance initializers and field initializers, and
    /// what only they call. A field written only then could be `final`.
    Construction,
    /// The lifecycle callbacks that run on the finished bean: `@PostConstruct`, `afterPropertiesSet`, a `@Bean`'s
    /// `initMethod`.
    PostConstruct,
    /// Once, when the application has started: runners, `afterSingletonsInstantiated`, start-up event listeners.
    Startup,
    Shutdown,
    Scheduled,
    /// Once per message or application event.
    Listener,
    Request,
    Health,
}

impl Moment {
    /// The moment an XPath rule names; `setup` stands for `init` and `startup` together, `boundary` for `scheduled`
    /// and `listener`.
    pub fn named(name: &str) -> Option<&'static [Moment]> {
        Some(match name {
            "init" => &[Moment::Init],
            "construction" => &[Moment::Construction],
            "post-construct" => &[Moment::PostConstruct],
            "startup" => &[Moment::Startup],
            "setup" => &[Moment::Init, Moment::Startup],
            "shutdown" => &[Moment::Shutdown],
            "scheduled" => &[Moment::Scheduled],
            "listener" => &[Moment::Listener],
            "boundary" => &[Moment::Scheduled, Moment::Listener],
            "request" => &[Moment::Request],
            "health" => &[Moment::Health],
            _ => return None,
        })
    }
}
