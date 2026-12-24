use serde_json::{Value, json};

mod index_support;
use index_support::{build, compile, scratch, set};

const SPRING: [(&str, &str); 6] = [
    (
        "org/springframework/boot/context/properties/ConfigurationProperties.java",
        "package org.springframework.boot.context.properties; import java.lang.annotation.*; @Retention(RetentionPolicy.RUNTIME) public @interface ConfigurationProperties { String value() default \"\"; String prefix() default \"\"; }",
    ),
    (
        "org/springframework/boot/context/properties/bind/Name.java",
        "package org.springframework.boot.context.properties.bind; import java.lang.annotation.*; @Retention(RetentionPolicy.RUNTIME) public @interface Name { String value(); }",
    ),
    (
        "org/springframework/boot/autoconfigure/condition/ConditionalOnProperty.java",
        "package org.springframework.boot.autoconfigure.condition; import java.lang.annotation.*; @Retention(RetentionPolicy.RUNTIME) public @interface ConditionalOnProperty { String prefix() default \"\"; String[] name() default {}; }",
    ),
    (
        "org/springframework/context/annotation/Bean.java",
        "package org.springframework.context.annotation; import java.lang.annotation.*; @Retention(RetentionPolicy.RUNTIME) public @interface Bean {}",
    ),
    (
        "org/springframework/web/bind/annotation/GetMapping.java",
        "package org.springframework.web.bind.annotation; import java.lang.annotation.*; @Retention(RetentionPolicy.RUNTIME) public @interface GetMapping {}",
    ),
    (
        "org/springframework/core/env/Environment.java",
        "package org.springframework.core.env; public interface Environment { String getProperty(String key); }",
    ),
];
const IMPORTS: &str = "import org.springframework.boot.context.properties.*; import org.springframework.boot.context.properties.bind.*; \
    import org.springframework.boot.autoconfigure.condition.*; import org.springframework.context.annotation.*; \
    import org.springframework.web.bind.annotation.*; import org.springframework.core.env.*; import java.util.*;";
const SHOP: &str = "@ConfigurationProperties(\"shop\") public class Shop {\n\
    private String currency;\n\
    private int retryLimit;\n\
    public String getCurrency() { return currency; }\n\
    public void setCurrency(String currency) { this.currency = currency; }\n\
    public int getRetryLimit() { return retryLimit; }\n\
    public void setRetryLimit(int retryLimit) { this.retryLimit = retryLimit; }\n\
    }";
const READER: &str = "class Prices { String money(Shop shop) { return shop.getCurrency(); } }";

struct Case<'a> {
    settings: &'a str,
    user: &'a str,
    resource: Option<(&'a str, &'a str)>,
    published: Option<bool>,
}

impl<'a> Case<'a> {
    fn new(settings: &'a str, user: &'a str) -> Case<'a> {
        Case { settings, user, resource: None, published: Some(false) }
    }

    fn run(&self, name: &str) -> Vec<Value> {
        let root = scratch(name);
        compile(&root, "spring", &SPRING, &[]);
        let settings = format!("package app; {IMPORTS}\n{}", self.settings);
        compile(&root, "core", &[("app/Shop.java", &settings)], &["spring"]);
        let user = format!("package app; {IMPORTS}\n{}", self.user);
        compile(&root, "web", &[("app/User.java", &user)], &["spring", "core"]);
        let resources = root.join("resources");
        std::fs::create_dir_all(&resources).expect("resources");
        if let Some((file, text)) = self.resource {
            std::fs::write(resources.join(file), text).expect("resource");
        }
        let requests = [
            json!({ "id": "core", "published": self.published, "sets": [set(&root, "main", "core")] }),
            json!({ "id": "web", "needs": ["core"], "published": false, "resources": [resources], "sets": [set(&root, "main", "web")] }),
        ];
        let built = build(&root, "inbox", &requests, json!([{ "id": "core" }, { "id": "web", "needs": ["core"] }]));
        let _ = std::fs::remove_dir_all(&root);
        built.report["findings"].as_array().expect("rows").clone()
    }
}

fn keys(rows: &[Value]) -> Vec<&str> {
    rows.iter().map(|row| row["values"]["key"].as_str().expect("key")).collect()
}

fn reported(name: &str, settings: &str, user: &str, expected: &[&str]) {
    let rows = Case::new(settings, user).run(name);
    assert_eq!(keys(&rows), expected, "{name}: {rows:?}");
}

#[test]
fn a_setting_no_module_reads_is_reported_where_it_is_declared() {
    let rows = Case::new(SHOP, READER).run("setter");
    assert_eq!(keys(&rows), ["shop.retry-limit"]);
    assert_eq!(rows[0]["rule"], "structure/unread-setting");
    assert_eq!(rows[0]["symbol"], "app.Shop#retryLimit");
    assert_eq!(rows[0]["line"], 4);
    assert!(rows[0]["source"].as_str().expect("source").ends_with("core/src/app/Shop.java"));
}

#[test]
fn records_nested_groups_lists_and_bean_methods_are_followed() {
    let record = "@ConfigurationProperties(\"shop\") public record Shop(String currency, int retryLimit) {}";
    let read = "class Prices { String money(Shop shop) { return shop.currency(); } }";
    reported("record", record, read, &["shop.retry-limit"]);
    let nested = "@ConfigurationProperties(prefix = \"shop\") public record Shop(Pool pool, List<Pool> spares) {\n\
        public record Pool(int size, int idleTime) {} }";
    let read = "class Prices { int size(Shop shop) { int all = shop.pool().size(); for (Shop.Pool one : shop.spares()) { all += one.size(); } return all; } }";
    reported("nested", nested, read, &["shop.pool.idle-time"]);
    let plain = SHOP.replace("@ConfigurationProperties(\"shop\") ", "");
    let bean = format!("{READER} class Setup {{ @Bean @ConfigurationProperties(\"store\") Shop shop() {{ return new Shop(); }} }}");
    reported("bean", &plain, &bean, &["store.retry-limit"]);
    let compact = "@ConfigurationProperties(\"shop\") public record Shop(String currency, String region) {\n\
        public Shop { region = region != null ? region : \"eu\"; } }";
    let read = "class Prices { String money(Shop shop) { return shop.currency(); } }";
    reported("compact", compact, read, &["shop.region"]);
}

#[test]
fn a_null_check_and_an_own_description_do_not_read_a_setting() {
    let described = SHOP.replace("public int getRetryLimit()", "public String toString() { return currency + retryLimit; }\npublic int getRetryLimit()");
    let user = "class Prices { private final Shop shop; Prices(Shop shop) { this.shop = Objects.requireNonNull(shop); } \
        String money() { Shop own = shop; return own == null ? null : own.getCurrency(); } }";
    reported("described", &described, user, &["shop.retry-limit"]);
}

#[test]
fn a_startup_log_or_a_service_holding_the_settings_reads_nothing_more() {
    let logged = SHOP.replace(
        "public int getRetryLimit()",
        "void print() { System.out.println(currency + \" \" + retryLimit); }\npublic int getRetryLimit()",
    );
    reported("logged", &logged, READER, &["shop.retry-limit"]);
    let service = "class Prices { private final Shop shop; protected Shop seen; Prices(Shop shop) { this.shop = shop; seen = shop; } \
        String money() { return shop.getCurrency(); } } \
        class Desk { Runnable open(Shop shop) { Prices prices = new Prices(shop); Object any = prices; return () -> prices.money(); } }";
    reported("service", SHOP, service, &["shop.retry-limit"]);
}

#[test]
fn a_setting_read_in_any_way_is_not_reported() {
    let users = [
        "int limit(Shop shop) { return shop.getRetryLimit(); }",
        "java.util.function.ToIntFunction<Shop> limit() { return Shop::getRetryLimit; }",
        "java.util.function.Supplier<Integer> limit(Shop shop) { return () -> shop.getRetryLimit(); }",
        "@ConditionalOnProperty(name = \"shop.retry-limit\") void a() {}",
        "@ConditionalOnProperty(prefix = \"shop\", name = {\"retryLimit\"}) void a() {}",
        "String limit(Environment environment) { return environment.getProperty(\"shop.retryLimit\"); }",
        "String limit(Environment environment, String name) { return environment.getProperty(\"shop.\" + name); }",
        "String limit() { return System.getenv(\"SHOP_RETRY_LIMIT\"); }",
        "static final String RULE = \"@shop.retryLimit > 3\";",
        "static final String RULE = \"#{shop.getRetryLimit()}\";",
    ];
    for (at, user) in users.into_iter().enumerate() {
        reported(&format!("read{at}"), SHOP, &format!("{READER} class Limits {{ {user} }}"), &[]);
    }
}

#[test]
fn settings_passed_on_whole_are_not_reported() {
    let users = [
        "String all(Shop shop) { return \"\" + shop; }",
        "String all(Shop shop) { return String.valueOf(shop); }",
        "String all(Shop shop) { return shop.toString(); }",
        "Object all(Shop shop) { return shop; }",
        "Object kept; void all(Shop shop) { kept = shop; }",
        "Object[] all(Shop shop) { return new Object[] { shop }; }",
        "void all(Shop shop, Map<String, Object> model) { Shop other = shop; model.put(\"shop\", other); }",
        "@GetMapping public Shop all() { return new Shop(); }",
        "java.util.function.Supplier<Shop> all(Shop shop) { return () -> shop; }",
        "private Shop shop; public Shop getShop() { return shop; }",
        "Class<?> all(Shop shop) { return shop.getClass(); }",
    ];
    for (at, user) in users.into_iter().enumerate() {
        reported(&format!("whole{at}"), SHOP, &format!("{READER} class Whole {{ {user} }}"), &[]);
    }
}

#[test]
fn a_group_or_list_passed_on_whole_is_not_reported() {
    let nested = "@ConfigurationProperties(\"shop\") public record Shop(Pool pool, List<Pool> spares) {\n\
        public record Pool(int size, int idleTime) {} }";
    let read = "class Prices { int size(Shop shop) { return shop.pool().size(); } }";
    let users = [
        "class Page { private final Shop.Pool pool; Page(Shop shop) { pool = shop.pool(); } public Shop.Pool getPool() { return pool; } } \
         class Pages { Object page(Shop shop) { return new Page(shop); } }",
        "class Lists { String all(Shop shop) { return String.valueOf(shop.spares()); } }",
        "class Roots { Object all(Shop shop) { return shop; } }",
        "class Bigger { Object size(Shop shop) { return Optional.of(shop).map(Shop::pool); } }",
    ];
    for (at, user) in users.into_iter().enumerate() {
        reported(&format!("group{at}"), nested, &format!("{read} {user}"), &[]);
    }
}

#[test]
fn settings_the_class_itself_uses_or_marks_are_not_reported() {
    let changed = [
        SHOP.replace("private int retryLimit", "@Deprecated private int retryLimit"),
        SHOP.replace("public int getRetryLimit()", "@Deprecated public int getRetryLimit()"),
        SHOP.replace("public int getRetryLimit()", "public boolean retries() { return retryLimit > 0; }\npublic int getRetryLimit()"),
        SHOP.replace("this.retryLimit = retryLimit;", "this.retryLimit = retryLimit; System.setProperty(\"limit\", \"\" + retryLimit);"),
        SHOP.replace("public void setRetryLimit", "void applyRetryLimit"),
        SHOP.replace("class Shop", "class Shop extends java.util.Observable"),
        SHOP.replace("@ConfigurationProperties(\"shop\") ", ""),
        SHOP.replace("private int retryLimit", "@Marked private int retryLimit")
            + " @java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.RUNTIME) @interface Marked {}",
    ];
    for (at, settings) in changed.iter().enumerate() {
        reported(&format!("own{at}"), settings, READER, &[]);
    }
    reported("nobody", SHOP, "class Prices {}", &[]);
}

#[test]
fn names_in_resources_count_only_where_they_are_read() {
    let run = |name: &str, file: &str, text: &str| {
        Case { resource: Some((file, text)), ..Case::new(SHOP, READER) }.run(name).len()
    };
    assert_eq!(run("written", "application.yml", "shop:\n  retry-limit: 3\nother: a.b\n"), 1);
    assert_eq!(run("properties", "application.properties", "shop.retry-limit=3\n"), 1);
    assert_eq!(run("metadata", "additional-spring-configuration-metadata.json", "{\"name\": \"shop.retry-limit\"}"), 1);
    assert_eq!(run("placeholder", "application.properties", "worker.limit=${shop.retry-limit:3}\n"), 0);
    assert_eq!(run("xml", "logback-spring.xml", "<springProperty source=\"shop.retry-limit\"/>"), 0);
}

#[test]
fn a_published_or_unseen_module_keeps_the_rule_silent() {
    assert_eq!(Case { published: Some(true), ..Case::new(SHOP, READER) }.run("published"), Vec::<Value>::new());
    assert_eq!(Case { published: None, ..Case::new(SHOP, READER) }.run("unsaid"), Vec::<Value>::new());
    let root = scratch("unseen-settings");
    compile(&root, "spring", &SPRING, &[]);
    let (settings, reader) = (format!("package app; {IMPORTS}\n{SHOP}"), format!("package app;\n{READER}"));
    compile(&root, "core", &[("app/Shop.java", &settings), ("app/Prices.java", &reader)], &["spring"]);
    let request = [json!({ "id": "core", "published": false, "sets": [set(&root, "main", "core")] })];
    let whole = build(&root, "whole", &request, json!([{ "id": "core" }]));
    let partial = build(&root, "partial", &request, json!([{ "id": "core" }, { "id": "web", "needs": ["core"] }]));
    let unrelated = build(&root, "unrelated", &request, json!([{ "id": "core" }, { "id": "other" }]));
    let _ = std::fs::remove_dir_all(root);
    assert_eq!(whole.report["findings"].as_array().map(Vec::len), Some(1));
    assert_eq!(partial.report["findings"], json!([]));
    assert_eq!(unrelated.report["findings"], json!([]));
}
