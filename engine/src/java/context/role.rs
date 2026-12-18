//! The one list of each code role: what a framework fills or what a test runner skips, so a rule does not mistake
//! that code for code the project writes and calls itself. Rules ask these lists through `pmd/xpath/facts/role.rs`.
use super::lifecycle;

/// Stereotypes whose class the container builds through its constructor, so the constructor's parameters are
/// injection points. An annotation that carries one of them counts too, when the class path has it.
pub const STEREOTYPES: &[&str] = &[
    "org.springframework.stereotype.Component",
    "org.springframework.stereotype.Service",
    "org.springframework.stereotype.Repository",
    "org.springframework.stereotype.Controller",
    "org.springframework.web.bind.annotation.RestController",
    "org.springframework.web.bind.annotation.ControllerAdvice",
    "org.springframework.web.bind.annotation.RestControllerAdvice",
    "org.springframework.context.annotation.Configuration",
    "org.springframework.boot.autoconfigure.AutoConfiguration",
    "org.springframework.boot.SpringBootConfiguration",
    "org.springframework.boot.test.context.TestConfiguration",
    "jakarta.inject.Named",
    "javax.inject.Named",
];

/// Annotations on a method or constructor whose every parameter the container fills.
pub const INJECTING_METHODS: &[&str] = &[
    lifecycle::BEAN,
    "org.springframework.beans.factory.annotation.Autowired",
    "jakarta.inject.Inject",
    "javax.inject.Inject",
];

/// Annotations on a parameter that tell the container which value to put there.
pub const INJECTED_PARAMETERS: &[&str] = &[
    "org.springframework.beans.factory.annotation.Value",
    "org.springframework.beans.factory.annotation.Qualifier",
    "org.springframework.beans.factory.annotation.Autowired",
    "jakarta.inject.Named",
    "javax.inject.Named",
];

/// Classes that configure a container instead of holding tests: a test runner never runs them as a test class.
pub const CONFIGURATIONS: &[&str] = &[
    "org.springframework.context.annotation.Configuration",
    "org.springframework.boot.test.context.TestConfiguration",
    "org.springframework.boot.SpringBootConfiguration",
    "org.springframework.boot.autoconfigure.AutoConfiguration",
];
