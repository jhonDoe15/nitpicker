//! The published container images the moving-image rules judge (#4973, #5457). Any other name may be one the
//! project builds itself, which no registry moves. The Java XPath and the ESLint rule carry the same list.

/// Docker official images and well known vendor images.
pub const PUBLISHED: &[&str] = &[
    "adminer",
    "alpine",
    "amazon/dynamodb-local",
    "apache/kafka",
    "apache/kafka-native",
    "apache/pulsar",
    "axllent/mailpit",
    "busybox",
    "cassandra",
    "clickhouse",
    "clickhouse/clickhouse-server",
    "cockroachdb/cockroach",
    "confluentinc/cp-kafka",
    "confluentinc/cp-schema-registry",
    "confluentinc/cp-zookeeper",
    "consul",
    "couchbase",
    "couchdb",
    "debian",
    "docker.elastic.co/elasticsearch/elasticsearch",
    "docker.redpanda.com/redpandadata/redpanda",
    "eclipse-mosquitto",
    "elasticsearch",
    "grafana/grafana",
    "haproxy",
    "hashicorp/consul",
    "hashicorp/vault",
    "hivemq/hivemq-ce",
    "httpd",
    "influxdb",
    "jaegertracing/all-in-one",
    "localstack/localstack",
    "mailhog/mailhog",
    "mariadb",
    "mcr.microsoft.com/azure-storage/azurite",
    "mcr.microsoft.com/mssql/server",
    "memcached",
    "minio/minio",
    "mockserver/mockserver",
    "mongo",
    "mysql",
    "nats",
    "neo4j",
    "nginx",
    "node",
    "pgvector/pgvector",
    "postgis/postgis",
    "postgres",
    "prom/prometheus",
    "python",
    "qdrant/qdrant",
    "quay.io/keycloak/keycloak",
    "rabbitmq",
    "redis",
    "redis/redis-stack",
    "redis/redis-stack-server",
    "redpandadata/redpanda",
    "registry",
    "scylladb/scylla",
    "solr",
    "sonarqube",
    "timescale/timescaledb",
    "traefik",
    "ubuntu",
    "valkey/valkey",
    "wiremock/wiremock",
    "zookeeper",
];

/// Whether `name` is a published image with no fixed version: untagged, or tagged `latest`.
pub fn unpinned(name: &str) -> bool {
    let short = name
        .strip_prefix("docker.io/")
        .map_or(name, |rest| rest.strip_prefix("library/").unwrap_or(rest));
    PUBLISHED.contains(&short.strip_suffix(":latest").unwrap_or(short))
}

#[cfg(test)]
mod tests {
    use super::{PUBLISHED, unpinned};

    #[test]
    fn only_a_published_name_without_a_version_is_unpinned() {
        for name in [
            "redis",
            "redis:latest",
            "docker.io/library/redis",
            "docker.io/minio/minio:latest",
        ] {
            assert!(unpinned(name), "{name}");
        }
        for name in [
            "redis:7.4",
            "redis@sha256:00",
            "orders-service:latest",
            "localhost/redis",
            "ghcr.io/acme/redis",
        ] {
            assert!(!unpinned(name), "{name}");
        }
    }

    #[test]
    fn the_java_and_eslint_rules_carry_the_same_list() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
        let read = |path: &str| std::fs::read_to_string(format!("{root}/{path}")).expect(path);
        let xpath = read("languages/java/gradle/rulesets/pmd-test-ruleset/MovingImageInTest.xml");
        assert!(xpath.contains(&format!("({})'", PUBLISHED.join("|").replace('.', "\\."))));
        let eslint = read("languages/typescript/preset/eslint-plugin/rules/test-runtime/images/published-images.mts");
        let listed: Vec<&str> = eslint.split('\'').skip(1).step_by(2).collect();
        assert_eq!(listed, PUBLISHED);
    }
}
