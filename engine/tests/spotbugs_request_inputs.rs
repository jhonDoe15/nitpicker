//! PATH_TRAVERSAL_IN and URLCONNECTION_SSRF_FD and where request input comes from. FindSecBugs 1.14.0 takes the
//! parameters of some request annotations as tainted (priority 1), by full name; any other value it reports at
//! priority 2 as of unknown origin. The hardened engine drops those of unknown origin, most of which come from
//! configuration, but keeps request input it recognises from types: the parameters of Play 1 controller actions,
//! Jakarta JAX-RS and Spring `@CookieValue` parameters. The exact run must match SpotBugs 4.9.8 with FindSecBugs
//! 1.14.0 on the same sources, compiled; the hardened run keeps only request input.
use std::process::Command;

const SOURCES: &[(&str, &str)] = &[
    (
        "app/own/RequestParam.java",
        "package app.own;

import java.lang.annotation.*;

@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.PARAMETER)
public @interface RequestParam {
    String value() default \"\";
}
",
    ),
    (
        "app/web/Files.java",
        "package app.web;

import java.io.File;
import java.io.IOException;
import java.net.URL;
import java.net.URLConnection;
import play.mvc.Controller;

public class Files extends Controller {
    static String root = System.getProperty(\"files.root\");

    public static void show(String name) {
        renderText(new File(name).length());
    }

    public static void fetch(String address) throws IOException {
        URLConnection connection = new URL(address).openConnection();
        renderText(connection.getContentType());
    }

    public static void nested(String name) {
        renderText(size(name));
    }

    static long size(String name) {
        return new File(name).length();
    }

    public static void configured() {
        renderText(new File(root).length());
    }

    public void instance(String name) {
        renderText(new File(name).length());
    }

    private static void hidden(String name) {
        renderText(new File(name).length());
    }
}
",
    ),
    (
        "app/web/Mixed.java",
        "package app.web;

import java.io.File;
import org.springframework.web.bind.annotation.CookieValue;
import org.springframework.web.bind.annotation.ModelAttribute;
import org.springframework.web.bind.annotation.RequestHeader;

public class Mixed {
    public long header(@javax.ws.rs.HeaderParam(\"h\") String name) {
        return new File(name).length();
    }

    public long springHeader(@RequestHeader(\"h\") String name) {
        return new File(name).length();
    }

    public long jakarta(@jakarta.ws.rs.QueryParam(\"q\") String name) {
        return new File(name).length();
    }

    public long cookie(@CookieValue(\"c\") String name) {
        return new File(name).length();
    }

    public long model(@ModelAttribute(\"m\") String name) {
        return new File(name).length();
    }

    public long own(@app.own.RequestParam(\"r\") String name) {
        return new File(name).length();
    }
}
",
    ),
    (
        "app/web/Plain.java",
        "package app.web;

import java.io.File;
import java.io.IOException;
import java.net.URL;

public class Plain {
    public static long show(String name) {
        return new File(name).length();
    }

    public static Object fetch(String address) throws IOException {
        return new URL(address).openConnection().getContentType();
    }
}
",
    ),
    (
        "jakarta/ws/rs/QueryParam.java",
        "package jakarta.ws.rs;

import java.lang.annotation.*;

@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.PARAMETER)
public @interface QueryParam {
    String value() default \"\";
}
",
    ),
    (
        "javax/ws/rs/HeaderParam.java",
        "package javax.ws.rs;

import java.lang.annotation.*;

@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.PARAMETER)
public @interface HeaderParam {
    String value() default \"\";
}
",
    ),
    (
        "org/springframework/web/bind/annotation/CookieValue.java",
        "package org.springframework.web.bind.annotation;

import java.lang.annotation.*;

@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.PARAMETER)
public @interface CookieValue {
    String value() default \"\";
}
",
    ),
    (
        "org/springframework/web/bind/annotation/ModelAttribute.java",
        "package org.springframework.web.bind.annotation;

import java.lang.annotation.*;

@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.PARAMETER)
public @interface ModelAttribute {
    String value() default \"\";
}
",
    ),
    (
        "org/springframework/web/bind/annotation/RequestHeader.java",
        "package org.springframework.web.bind.annotation;

import java.lang.annotation.*;

@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.PARAMETER)
public @interface RequestHeader {
    String value() default \"\";
}
",
    ),
    (
        "play/mvc/Controller.java",
        "package play.mvc;

public class Controller {
    protected static void renderText(Object text) {
    }
}
",
    ),
];

fn findings(flags: &[&str]) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-request-inputs-{}-{}",
        flags.len(),
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, source) in SOURCES {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, source).expect("write");
    }
    let out = dir.join("out.sarif");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--format", "sarif", "--out"])
        .arg(&out)
        .args(flags)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut found: Vec<String> = report["runs"][0]["results"]
        .as_array()
        .expect("results")
        .iter()
        .filter(|result| {
            matches!(
                result["ruleId"].as_str(),
                Some("PATH_TRAVERSAL_IN" | "URLCONNECTION_SSRF_FD")
            )
        })
        .map(|result| {
            let place = &result["locations"][0]["physicalLocation"];
            let file = place["artifactLocation"]["uri"]
                .as_str()
                .expect("uri")
                .rsplit('/')
                .next()
                .expect("file")
                .to_string();
            format!(
                "{file}:{}:p{}",
                place["region"]["startLine"], result["properties"]["priority"]
            )
        })
        .collect();
    found.sort();
    found
}

/// What SpotBugs 4.9.8 with FindSecBugs 1.14.0 reports, but Files.java:30, a static field set from
/// `System.getProperty`, which the exact engine does not follow (it did not before either).
#[test]
fn exact_run_takes_request_annotations_by_full_name() {
    let expected = [
        "Files.java:13:p2",
        "Files.java:17:p2",
        "Files.java:26:p2",
        "Files.java:34:p2",
        "Files.java:38:p2",
        "Mixed.java:10:p1",
        "Mixed.java:14:p1",
        "Mixed.java:18:p2",
        "Mixed.java:22:p2",
        "Mixed.java:26:p2",
        "Mixed.java:30:p2",
        "Plain.java:13:p2",
        "Plain.java:9:p2",
    ];
    assert_eq!(findings(&["--spotbugs-exact"]), expected);
}

/// Kept: the FindSecBugs sources (Mixed 10, 14), Play actions (Files 13, 17) and a helper an action hands its
/// parameter (26), Jakarta JAX-RS (Mixed 18) and `@CookieValue` (22). Dropped: a value from configuration (Files 30),
/// an instance and a private method of the controller (34, 38), a plain class (Plain), `@ModelAttribute` (Mixed 26)
/// and an annotation of another package with a FindSecBugs name (30).
#[test]
fn hardened_run_keeps_request_input_it_recognises() {
    let expected = [
        "Files.java:13:p2",
        "Files.java:17:p2",
        "Files.java:26:p2",
        "Mixed.java:10:p1",
        "Mixed.java:14:p1",
        "Mixed.java:18:p2",
        "Mixed.java:22:p2",
    ];
    assert_eq!(findings(&[]), expected);
}
