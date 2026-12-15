package p;

import java.util.concurrent.Future;
import java.util.function.Consumer;

/** A future a framework completes, with a completion callback that receives the future itself. */
public abstract class Promise<V> implements Future<V> {
    public abstract void onRedeem(Consumer<Promise<V>> action);
}
