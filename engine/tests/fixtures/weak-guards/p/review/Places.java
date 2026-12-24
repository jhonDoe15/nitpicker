package p.review;

import static org.junit.jupiter.api.Assertions.assertAll;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.Mockito.verify;

import java.util.Map;

class Places {
  interface Worker {
    void enable(Object task);
    void stop();
  }

  interface Coordinator {
    Worker worker();
  }

  void theGuardedValueIsVerified(Coordinator coordinator, Object task) {
    assertNotNull(coordinator.worker());
    verify(coordinator.worker()).enable(task);
    assertNotNull(coordinator.worker());
    verify(coordinator.worker()).stop();
  }

  void aVerifyOfAnythingPinsNothing(Coordinator coordinator) {
    assertNotNull(coordinator.worker()); // weak
    verify(coordinator.worker()).enable(any());
  }

  void guardInAResourceBlock(Map<String, Integer> sizes) throws Exception {
    try (AutoCloseable scope = () -> {}) {
      assertNotNull(sizes.get("a"));
    }
    assertEquals(1, sizes.get("a"));
  }

  void guardInAnIf(Map<String, Integer> sizes, boolean strict) {
    if (strict) {
      assertNotNull(sizes.get("a"));
    }
    assertEquals(1, sizes.get("a"));
  }

  void guardInAGroup(Map<String, Integer> sizes) {
    assertAll(() -> {
      assertNotNull(sizes.get("a"));
    });
    assertEquals(1, sizes.get("a"));
  }

  void checkInTheOtherBranch(Map<String, Integer> sizes, boolean strict) {
    if (strict) {
      assertNotNull(sizes.get("a")); // weak
    } else {
      assertEquals(1, sizes.get("a"));
    }
  }

  void checkInTheSameBranch(Map<String, Integer> sizes, int mode) {
    switch (mode) {
      case 1:
        assertNotNull(sizes.get("a"));
        assertEquals(1, sizes.get("a"));
        break;
      case 2:
        assertNotNull(sizes.get("b")); // weak
        break;
      default:
        assertEquals(1, sizes.get("b"));
    }
  }

  void checkOnlyWhenTheGuardFails(Map<String, Integer> sizes) {
    try {
      assertNotNull(sizes.get("a")); // weak
    } catch (IllegalStateException e) {
      assertEquals(1, sizes.get("a"));
    }
  }

  void sameNamesInSiblingBlocks(Map<String, Integer> first, Map<String, Integer> second) {
    {
      Integer size = first.get("a");
      assertNotNull(size); // weak
    }
    {
      Integer size = second.get("a");
      assertEquals(1, size);
    }
  }
}
