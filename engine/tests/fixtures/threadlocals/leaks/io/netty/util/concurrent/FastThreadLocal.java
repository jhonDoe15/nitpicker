package io.netty.util.concurrent;

/** A stand-in for Netty's class, with the members the fixtures call. */
public class FastThreadLocal<V> {
    public static void removeAll() {
    }

    public final V get() {
        return null;
    }

    public final void set(V value) {
    }

    public final void remove() {
    }
}
