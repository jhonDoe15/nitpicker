package shop.model;

public enum Status {
    OPEN {
        @Override
        public boolean done() {
            int steps = 0;
            return steps > 1;
        }
    },
    CLOSED;

    public boolean done() {
        return true;
    }
}
