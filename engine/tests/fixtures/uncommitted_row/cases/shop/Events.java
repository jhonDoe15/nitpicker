package shop;

final class Events {
    record Created(String note, Long orderId) {}

    record Added(Order order) {}

    record Early(Long orderId) {}

    record AfterCommit(Long orderId) {}

    record InCaller(Long orderId) {}

    record Sometimes(Long orderId, String kind) {}

    static class Filled {
        private Long orderId;

        Long getOrderId() {
            return orderId;
        }

        void setOrderId(Long orderId) {
            this.orderId = orderId;
        }
    }
}
