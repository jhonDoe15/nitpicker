package shop.it;

import org.springframework.boot.test.context.SpringBootTest;
import org.springframework.boot.test.context.TestConfiguration;
import org.springframework.boot.test.mock.mockito.MockBean;
import org.springframework.test.annotation.DirtiesContext;

@SpringBootTest
class ContextIT {}

@SpringBootTest
@DirtiesContext
class DirtyIT {}

@DirtiesContext
class OwningIT {
  @MockBean Object service;
}

@DirtiesContext
class NestedConfigIT {
  @TestConfiguration
  static class Extra {}
}

class MethodDirtyIT {
  @DirtiesContext
  void resets() {}
}
