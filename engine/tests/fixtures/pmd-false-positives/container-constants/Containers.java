import org.testcontainers.junit.jupiter.Container;

interface Containers {
  @Container
  Object MONGO = new Object();

  @Deprecated
  int LIMIT = 3;

  int SIZE = 4;
}
