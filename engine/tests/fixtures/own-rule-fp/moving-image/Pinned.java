import org.testcontainers.containers.GenericContainer;
import org.testcontainers.utility.DockerImageName;

class Pinned {
    private static final DockerImageName POSTGRES = DockerImageName.parse("postgres");
    private static final DockerImageName REDIS = DockerImageName.parse("redis");

    Object tagged = new GenericContainer<>("postgres:17.2");
    Object digest = new GenericContainer<>("redis@sha256:0000000000000000000000000000000000000000000000000000000000000000");
    Object registryPort = new GenericContainer<>("localhost:5000/app:1.4");
    Object local = new GenericContainer<>("localhost/app-under-test");
    Object version = new GenericContainer<>("5.4.3");
    Object retagged = new GenericContainer<>(POSTGRES.withTag("17.2"));
    Object overridden = new GenericContainer<>(DockerImageName.parse("redis:latest").withTag("7.4"));
    Object fromProperty = new GenericContainer<>(System.getProperty("image", "redis:latest"));
    Object substitute = new GenericContainer<>(
            DockerImageName.parse("postgis/postgis:16-3.4").asCompatibleSubstituteFor(DockerImageName.parse("postgres")));
    boolean compatible = DockerImageName.parse("postgres:17").isCompatibleWith(POSTGRES);
    String text = "postgres:latest";

    private final String image = "redis";
    private static final DockerImageName SHARED = DockerImageName.parse("nginx:latest");
    private static final DockerImageName BASE = DockerImageName.parse("redis:latest");
    Object retaggedBase = new GenericContainer<>(BASE.withTag("7.4"));
    String parsed = DockerImageName.parse("redis:latest").toString();
    Object own = new AppContainer("orders");
    Object builtByProject = new GenericContainer<>("orders-service:latest");
    Object privateRegistry = new GenericContainer<>("registry.example.com:5000/acme/queue");
    Object ownRetagged = new GenericContainer<>(DockerImageName.parse("orders-service").withTag("latest"));

    Object ownSubstitute = new GenericContainer<>(
            DockerImageName.parse("acme/pg").asCompatibleSubstituteFor("postgres").withTag("latest"));

    Object shadowed(String image) {
        return new GenericContainer<>(image);
    }

    Object reassigned() {
        String name = "redis";
        name = name + ":7.4";
        return new GenericContainer<>(name);
    }
}

class AppContainer extends GenericContainer<AppContainer> {
    AppContainer(String databaseName) {
        super("acme/app:1.2");
    }
}
