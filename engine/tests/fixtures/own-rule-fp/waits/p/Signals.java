package p;

import java.util.concurrent.Future;
import java.util.function.Consumer;

/** A source that hands listeners futures it did not complete. */
public interface Signals {
    void addListener(Consumer<Future<String>> listener);
}
