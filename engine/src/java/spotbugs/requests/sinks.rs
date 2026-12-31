//! What `CrossSiteScripting` takes as a sink and says about it.
pub const COOKIE: &str = "HRS_REQUEST_PARAMETER_TO_COOKIE";
pub const HEADER: &str = "HRS_REQUEST_PARAMETER_TO_HTTP_HEADER";
pub const JSP: &str = "XSS_REQUEST_PARAMETER_TO_JSP_WRITER";
pub const SERVLET: &str = "XSS_REQUEST_PARAMETER_TO_SERVLET_WRITER";
pub const ERROR: &str = "XSS_REQUEST_PARAMETER_TO_SEND_ERROR";
pub const ABSOLUTE: &str = "PT_ABSOLUTE_PATH_TRAVERSAL";
pub const RELATIVE: &str = "PT_RELATIVE_PATH_TRAVERSAL";

pub const PATTERNS: &[&str] = &[COOKIE, HEADER, JSP, SERVLET, ERROR, ABSOLUTE, RELATIVE];
pub const MARKS: &[&str] = &["getParameter", "getQueryString", "getHeader"];

/// The classes whose constructor opens the file its first argument names.
pub const FILES: &[&str] = &[
    "java.io.File",
    "java.io.FileReader",
    "java.io.FileWriter",
    "java.io.FileInputStream",
    "java.io.FileOutputStream",
    "java.io.RandomAccessFile",
    "java.io.PrintWriter",
    "java.io.PrintStream",
    "java.util.Formatter",
    "java.util.zip.ZipFile",
    "java.util.jar.JarFile",
];

pub fn message(pattern: &str) -> &'static str {
    match pattern {
        COOKIE => "HTTP cookie formed from untrusted input",
        HEADER => "HTTP parameter directly written to HTTP header output",
        JSP => "HTTP parameter directly written to JSP output, giving reflected XSS vulnerability",
        SERVLET => "HTTP parameter written to Servlet output",
        ERROR => "HTTP parameter written to Servlet error page",
        ABSOLUTE => "Absolute path traversal",
        _ => "Relative path traversal",
    }
}

/// Whether a class is the named one of either servlet package.
pub fn servlet(class: &str, name: &str) -> bool {
    class
        .strip_prefix("javax.servlet.")
        .or_else(|| class.strip_prefix("jakarta.servlet."))
        == Some(name)
}
