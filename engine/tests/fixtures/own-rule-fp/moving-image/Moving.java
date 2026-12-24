import org.testcontainers.containers.GenericContainer;
import org.testcontainers.utility.DockerImageName;

class Moving {
    private static final String CACHE = "redis:latest";
    private static final DockerImageName QUEUE = DockerImageName.parse("confluentinc/cp-kafka");

    Object untagged = new GenericContainer<>("postgres");
    Object latest = new GenericContainer<>("postgres:latest");
    Object constant = new GenericContainer<>(CACHE);
    Object queue = new GenericContainer<>(QUEUE);
    Object parsed = new GenericContainer<>(DockerImageName.parse("mysql"));
    Object built = new GenericContainer<>(new DockerImageName("apache/kafka:latest"));
    Object substitute = new GenericContainer<>(DockerImageName.parse("postgis/postgis").asCompatibleSubstituteFor("postgres"));
    Object retagged = new GenericContainer<>(DockerImageName.parse("redis").withTag("latest"));
    private static final DockerImageName BASE = DockerImageName.parse("redis");
    Object retaggedBase = new GenericContainer<>(BASE.withTag("latest"));
}

class CacheContainer extends GenericContainer<CacheContainer> {
    CacheContainer() {
        super("redis:latest");
    }
}
