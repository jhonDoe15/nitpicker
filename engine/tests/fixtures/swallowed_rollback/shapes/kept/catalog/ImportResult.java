package kept.catalog;

import java.util.ArrayList;
import java.util.List;

public class ImportResult {
    private final List<String> errors = new ArrayList<>();

    public void fail(String message) {
        errors.add(message);
    }

    public boolean failed() {
        return !errors.isEmpty();
    }
}
