import jakarta.inject.Inject;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.beans.factory.annotation.Qualifier;

final class Copying {
  private final String cache;

  @Inject
  Copying(
      Object config,
      String cache) {
    this.cache = cache;
  }

  String cache() {
    return cache;
  }
}

final class Mailing {
  private final String host;

  @Autowired
  Mailing(
      String host,
      int retries,
      @Qualifier("first") Object marked,
      Object ignoredFirst) {
    this.host = host;
  }

  @Autowired
  void configure(Object settings) {
  }

  String host() {
    return host;
  }
}

final class Chained {
  private final String host;

  @Inject
  Chained(String host, int retries) {
    this(host + retries);
  }

  Chained(String host) {
    this.host = host;
  }

  String host() {
    return host;
  }
}

final class Warming {
  private final String host;

  @Inject
  Warming(String host, StartupEvent started, Lifecycle order) {
    this.host = host;
  }

  String host() {
    return host;
  }
}
