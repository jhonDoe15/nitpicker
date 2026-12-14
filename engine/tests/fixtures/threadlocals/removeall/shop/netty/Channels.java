package shop.netty;

import io.netty.util.concurrent.FastThreadLocal;

/** A Netty FastThreadLocal set and never removed by name: EventLoop calls FastThreadLocal.removeAll(), so not reported. */
public class Channels {
    private static final FastThreadLocal<String> PEER = new FastThreadLocal<>();

    public void active(String peer) {
        PEER.set(peer);
    }
}
