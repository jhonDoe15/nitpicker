package shop.tests.nested;

import org.junit.jupiter.api.Nested;
import org.junit.jupiter.api.Test;
import org.springframework.boot.test.context.SpringBootTest;

class ProbeHolder {
  @SpringBootTest
  static class Probe {}
}

class StaticTestHolder {
  @SpringBootTest
  static class Cases {
    @Test
    void loads() {}
  }
}

class NestedGroupHolder {
  @Nested
  @SpringBootTest
  class Group {}
}

class InterfaceTestHolder {
  interface Contract {
    @Test
    default void loads() {}
  }

  @SpringBootTest
  static class Child implements Contract {}
}

class OuterGroupHolder {
  @SpringBootTest
  static class Suite {
    @Nested
    class Group {
      @Test
      void loads() {}
    }
  }
}

class InheritedTestHolder {
  static class Base {
    @Test
    void loads() {}
  }

  @SpringBootTest
  static class Child extends Base {}
}
