import java.util.ArrayList;
import java.util.List;

public class TallyLazy {
    private volatile StringBuilder drawn;
    private final List<String> lazyLog = new ArrayList<>();

    StringBuilder drawn() {
        if (drawn == null) {
            synchronized (this) { // R
                if (drawn == null) {
                    lazyLog.add("first");
                    drawn = new StringBuilder();
                }
            }
        }
        return drawn;
    }

    void appendLazyLog(String line) {
        lazyLog.add(line);
    }
}
