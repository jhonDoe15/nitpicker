import org.springframework.transaction.annotation.Transactional;

public class Ledger {
    @Transactional
    public Entry record(String name) {
        return new Entry();
    }
}
