package shop.tests.dirty;

import org.springframework.boot.test.context.TestConfiguration;
import org.springframework.boot.test.mock.mockito.MockBean;
import org.springframework.boot.test.mock.mockito.SpyBean;
import org.springframework.context.annotation.Configuration;
import org.springframework.test.annotation.DirtiesContext;
import org.springframework.test.annotation.DirtiesContext.ClassMode;
import org.springframework.test.context.DynamicPropertySource;
import org.springframework.test.context.bean.override.mockito.MockitoBean;
import org.springframework.test.context.bean.override.mockito.MockitoSpyBean;

@DirtiesContext
class OwnTestConfigurationTest {
  @TestConfiguration
  static class Extra {}
}

@DirtiesContext
class OwnConfigurationTest {
  @Configuration
  static class Extra {}
}

@DirtiesContext
class PlainNestedTest {
  static class Extra {}
}

@DirtiesContext
class MockitoBeanTest {
  @MockitoBean Object service;
}

@DirtiesContext
class MockitoSpyBeanTest {
  @MockitoSpyBean Object service;
}

@DirtiesContext
class MockBeanTest {
  @MockBean Object service;
}

@DirtiesContext
class SpyBeanTest {
  @SpyBean Object service;
}

@DirtiesContext
class MetaReplacedTest {
  @ReplacedService Object service;
}

@DirtiesContext
class DynamicPropertiesTest {
  @DynamicPropertySource
  static void properties() {}
}

@DirtiesContext(classMode = ClassMode.AFTER_EACH_TEST_METHOD)
class EachMethodTest {
  @MockBean Object service;
}

@DirtiesContext(classMode = ClassMode.BEFORE_EACH_TEST_METHOD)
class BeforeEachMethodTest {
  @MockBean Object service;
}

@DirtiesContext(classMode = ClassMode.BEFORE_CLASS)
class BeforeClassTest {
  @MockBean Object service;
}

@ResetsContext
class MetaDirtyOwningTest {
  @MockBean Object service;
}

@DirtiesContext
class OwnsButMethodDirtiesTest {
  @MockBean Object service;

  @DirtiesContext
  void resets() {}
}

@DirtiesContext
class OwnedByOtherClassTest {}

class OtherClassConfig {
  @TestConfiguration
  static class Extra {}
}

@DirtiesContext(classMode = ClassMode.AFTER_CLASS)
class AfterClassTest {
  @MockBean Object service;
}

@DirtiesContext
class LocalConfigurationTest {
  void setUp() {
    @TestConfiguration
    class Local {}
  }
}

@DirtiesContext
class DeepConfigurationTest {
  static class Middle {
    @TestConfiguration
    static class Inner {}
  }
}
