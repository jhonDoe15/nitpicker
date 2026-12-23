//! BinderIdentityRestoredDangerously: a call to `android.os.Binder.restoreCallingIdentity` that sits in no `try`
//! statement. Error Prone reports it only in a compile for Android, so a plain Java run leaves it out. Error Prone
//! 2.50.0 looks at no `clearCallingIdentity` call and at no `finally` block: any enclosing `try` (its body, a catch,
//! its finally or a resource, also across an anonymous class or lambda boundary) silences the call, so the engine does
//! the same.
use crate::engine::nodes::java_kinds::Tag;
use super::Context;
use super::call_match::static_on_class;
use super::positions::preferred;
use crate::engine::source::ancestor;
use tree_sitter::Node;

pub fn binder_identity_restored_dangerously(context: &Context, call: Node) {
    if call.tag() != "method_invocation"
        || !context.resolver.index.android_compatible
        || !static_on_class(context, call, "android.os.Binder", &["restoreCallingIdentity"])
        || ancestor(call, &["try_statement", "try_with_resources_statement"]).is_some()
    {
        return;
    }
    context.report(
        "BinderIdentityRestoredDangerously",
        call,
        preferred(context, call),
        "A call to Binder.clearCallingIdentity() should be followed by Binder.restoreCallingIdentity() in a finally block. Otherwise the wrong Binder identity may be used by subsequent code.",
    );
}
