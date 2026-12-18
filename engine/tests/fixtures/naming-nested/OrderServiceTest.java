package p;

import org.junit.jupiter.api.Nested;
import org.junit.jupiter.api.Test;

class OrderServiceTest {
    @Nested
    class findByCustomer {
        @Test
        void emptyWhenCustomerUnknown() {}
    }

    @org.junit.jupiter.api.Nested
    class save {
    }

    static class helper {
    }
}

@Nested
class topLevel {
}
