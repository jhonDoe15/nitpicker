package shop.tests;

import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import org.springframework.boot.test.context.SpringBootTest;
import org.springframework.test.context.ContextConfiguration;
import org.springframework.test.context.junit.jupiter.SpringJUnitConfig;
import org.testcontainers.junit.jupiter.Testcontainers;

@Retention(RetentionPolicy.RUNTIME)
@SpringBootTest
@interface IntegrationTest {}

@IntegrationTest
class MetaAnnotatedTest {}

@Testcontainers
class ContainersTest {}

@SpringJUnitConfig
class JUnitConfigTest {}

@ContextConfiguration
class ConfiguredTest {}

enum Fixtures {
  ONE;
}

class OuterHolder {
  @SpringBootTest
  static class NestedBootTest {}

  @SpringBootTest
  abstract static class NestedAbstract {}

  void anonymous() {
    new Object() {};
  }
}
