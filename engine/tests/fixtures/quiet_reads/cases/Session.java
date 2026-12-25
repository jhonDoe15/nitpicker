public class Session implements AutoCloseable {
    private Ledger ledger;

    @Override
    public void close() {
        ledger.record("closed");
    }
}
