package shop.tests.dirty;

import org.springframework.test.annotation.DirtiesContext;

@DirtiesContext
class PlainDirtyTest {}

class MethodDirtyTest {
  @DirtiesContext
  void resets() {}
}

class MetaMethodDirtyTest {
  @ResetsContext
  void resets() {}
}

@DirtiesContext
class DirtyParent {}

class DirtyChildTest extends DirtyParent {}

class NestedHolder {
  @DirtiesContext
  static class NestedDirty {}
}
