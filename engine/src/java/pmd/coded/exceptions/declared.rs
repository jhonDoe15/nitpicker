//! PMD's `SignatureDeclareThrowsExceptionRule`: methods and constructors that declare `throws Exception`.
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit;

const TEST_CONFIGURATION: &[&str] = &[
    "org.junit.Before",
    "org.junit.BeforeClass",
    "org.junit.After",
    "org.junit.AfterClass",
    "org.testng.annotations.AfterClass",
    "org.testng.annotations.AfterGroups",
    "org.testng.annotations.AfterMethod",
    "org.testng.annotations.AfterSuite",
    "org.testng.annotations.AfterTest",
    "org.testng.annotations.BeforeClass",
    "org.testng.annotations.BeforeGroups",
    "org.testng.annotations.BeforeMethod",
    "org.testng.annotations.BeforeSuite",
    "org.testng.annotations.BeforeTest",
];

pub fn signature_declare_throws_exception(ctx: &Ctx, out: &mut Vec<Hit>) {
    for &list in ctx.all("ThrowsList") {
        let mut thrown = ctx.kids(list).iter();
        let is_exact = thrown.any(|written| ctx.type_is_exactly(*written, "java.lang.Exception"));
        if is_exact && !ctx.parent(list).is_some_and(|owner| is_ignored(ctx, owner)) {
            out.push(hit(list));
        }
    }
}

fn is_ignored(ctx: &Ctx, owner: u32) -> bool {
    let in_junit3_class = || {
        ctx.enclosing_type(owner)
            .is_some_and(|class| ctx.is_junit3_class(class))
    };
    if ctx.property_flag("IgnoreJUnitCompletely", false) && in_junit3_class() {
        return true;
    }
    let is_configuration = || {
        TEST_CONFIGURATION
            .iter()
            .any(|name| ctx.annotation_present(owner, name))
            || matches!(ctx.text(owner, "Name").as_str(), "setUp" | "tearDown") && in_junit3_class()
    };
    ctx.is(owner, "MethodDeclaration")
        && (ctx.flag(owner, "Overridden") || ctx.is_test_method(owner) || is_configuration())
}
