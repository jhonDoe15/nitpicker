package tfp;

import org.junit.Assert;
import org.junit.Test;

public class OrderServiceTests {
    @Test
    public void places() {
        Assert.assertTrue(new TestClock().now() == 0);
    }

    static class TestClock {
        public long now() {
            return 0;
        }
    }

    private static class TestResource {
    }
}

@interface ClusterTest {
}

class ConsumerClusterTest {
    @ClusterTest
    void polls() {
    }
}

class EmptyTests {
    void helper() {
    }
}
