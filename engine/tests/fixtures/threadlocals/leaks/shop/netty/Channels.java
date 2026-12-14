package shop.netty;

import io.netty.util.concurrent.FastThreadLocal;

/** A Netty FastThreadLocal set and never removed, with no FastThreadLocal.removeAll() in the run: reported. */
public class Channels {
    private static final FastThreadLocal<String> PEER = new FastThreadLocal<>();

    public void active(String peer) {
        PEER.set(peer);
    }
}
