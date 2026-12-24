package shop;

import org.testcontainers.containers.GenericContainer;
import org.testcontainers.containers.PostgreSQLContainer;
import org.testcontainers.utility.DockerImageName;

abstract class MovingImageTest {
  private static final String CACHE = "redis:latest"; // violation: MovingImageInTest
  private static final DockerImageName PINNED = DockerImageName.parse("postgres");

  GenericContainer<?> cache() {
    return new GenericContainer<>(CACHE);
  }

  PostgreSQLContainer<?> untaggedDatabase() {
    return new PostgreSQLContainer<>("postgres"); // violation: MovingImageInTest
  }

  PostgreSQLContainer<?> pinnedDatabase() {
    return new PostgreSQLContainer<>(PINNED.withTag("17.2"));
  }

  GenericContainer<?> pinnedCache() {
    return new GenericContainer<>("redis:7.4");
  }
}
