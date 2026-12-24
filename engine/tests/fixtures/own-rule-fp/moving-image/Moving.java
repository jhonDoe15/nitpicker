import org.testcontainers.containers.GenericContainer;
import org.testcontainers.utility.DockerImageName;

class Moving {
    private static final String CACHE = "redis:latest";
    private static final DockerImageName QUEUE = DockerImageName.parse("registry.example.com:5000/acme/queue");

    Object untagged = new GenericContainer<>("postgres");
    Object latest = new GenericContainer<>("postgres:latest");
    Object constant = new GenericContainer<>(CACHE);
    Object queue = new GenericContainer<>(QUEUE);
    Object parsed = new GenericContainer<>(DockerImageName.parse("mysql"));
    Object built = new GenericContainer<>(new DockerImageName("kafka:latest"));
    Object substitute = new GenericContainer<>(DockerImageName.parse("acme/postgis").asCompatibleSubstituteFor("postgres"));
    Object retagged = new GenericContainer<>(DockerImageName.parse("redis").withTag("latest"));
}

class CacheContainer extends GenericContainer<CacheContainer> {
    CacheContainer() {
        super("redis:latest");
    }
}
