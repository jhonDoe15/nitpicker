package p;

import java.util.concurrent.Future;
import java.util.function.Consumer;

/** A future whose listener receives the future itself once it is complete. */
public abstract class Eventual<V> implements Future<V> {
    public abstract void addListener(Consumer<Eventual<V>> listener);
}
