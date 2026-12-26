use super::moving_tag::MovingImage;
use crate::rust::rules::lines;

const MOVING: &str = r#"use testcontainers::{GenericImage, ImageExt};
use testcontainers_modules::postgres::Postgres;
const TAG: &str = "latest";
#[test]
fn starts() {
    let cache = GenericImage::new("redis", "latest");
    let queue = GenericImage::new("rabbitmq", TAG).with_env_var("A", "b");
    let database = Postgres::default().with_tag("latest");
    let chained = Postgres::default().with_user("x").with_tag("latest");
    let full = testcontainers::GenericImage::new("docker.io/minio/minio", "latest");
    let retagged = GenericImage::new("nginx", "1.27").with_tag("latest");
    let renamed = Postgres::default().with_name("postgis/postgis").with_tag("latest");
    let passed = docker.run(GenericImage::new("mongo", "latest"));
}
"#;

const PINNED: &str = r#"use testcontainers::{GenericImage, ImageExt, GenericBuildableImage};
use testcontainers_modules::postgres::Postgres;
use crate::releases::Release;
fn shipped() {
    let cache = GenericImage::new("redis", "latest");
}
#[test]
fn starts(tag: &str) {
    let own = GenericImage::new("orders-service", "latest");
    let registry = GenericImage::new("ghcr.io/acme/redis", "latest");
    let pinned = GenericImage::new("redis", "7.4");
    let retagged = GenericImage::new("redis", "latest").with_tag("7.4");
    let renamed = GenericImage::new("redis", "latest").with_name("acme/redis");
    let moved = Postgres::default().with_name("acme/postgres").with_tag("latest");
    let built = GenericBuildableImage::new("redis", "latest");
    let other = Release::new("redis", "latest").with_tag("latest");
    let given = GenericImage::new("redis", tag);
    let renamed_after = Postgres::default().with_tag("latest").with_name("acme/postgres");
    let retagged_after = Postgres::default().with_tag("latest").with_tag("17.2");
    let digest = GenericImage::new("redis", "latest").with_digest("sha256:00");
    let helper = common::start_at(GenericImage::new("redis", "latest"), "7.4");
    let qualified = ImageExt::with_tag(GenericImage::new("redis", "latest"), "7.4");
    let wrapped = testcontainers::ContainerRequest::from(own()).with_tag("latest");
    let wrapped_module = testcontainers_modules::testcontainers::ContainerRequest::from(own()).with_tag("latest");
}
"#;

const KEPT_AS_MODULE_NAME: &str = r#"use testcontainers::{GenericImage, ImageExt};
use testcontainers_modules::{postgres, redis};
#[test]
fn starts() {
    let redis = GenericImage::new("redis", "latest");
    let pinned = redis.with_tag("7.4");
    let postgres = GenericImage::new("acme/postgres", "1");
    let own = postgres.with_tag("latest");
}
"#;

const KEPT: &str = r#"use testcontainers::{GenericImage, ImageExt};
#[test]
fn starts() {
    let base = GenericImage::new("redis", "latest");
    let pinned = base.with_tag("7.4");
}
"#;

#[test]
fn the_latest_tag_of_a_published_image_is_reported() {
    assert_eq!(lines(&MovingImage, "tests/a.rs", MOVING), [6, 7, 8, 9, 10, 11, 12, 13]);
}

#[test]
fn other_tags_own_images_and_shipped_code_are_left_alone() {
    assert_eq!(lines(&MovingImage, "src/a.rs", PINNED), [0_usize; 0]);
    assert_eq!(lines(&MovingImage, "src/a.rs", KEPT), [0_usize; 0]);
    assert_eq!(lines(&MovingImage, "src/a.rs", KEPT_AS_MODULE_NAME), [0_usize; 0]);
}

#[test]
fn a_helper_counts_as_test_code_only_in_a_test_folder() {
    let helper = r#"use testcontainers::GenericImage;
async fn start_vault() {
    let vault = GenericImage::new("hashicorp/vault", "latest").start().await;
}
"#;
    for path in [
        "tests/common/vault.rs",
        "crates/a/benches/load.rs",
        "src/crates/a/tests/kms.rs",
    ] {
        assert_eq!(lines(&MovingImage, path, helper), [3], "{path}");
    }
    for path in ["src/vault.rs", "/home/tests/app/src/vault.rs"] {
        assert_eq!(lines(&MovingImage, path, helper), [0_usize; 0], "{path}");
    }
}
