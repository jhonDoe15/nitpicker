package p;

import java.util.ArrayList;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicInteger;

public class B {
    public int stackList() {
        new ArrayList<String>().add("x");
        return 1;
    }

    public int stackBuilder() {
        new StringBuilder().append("x");
        return 1;
    }

    public int bufferNotFollowed() {
        StringBuffer b = new StringBuffer();
        b.append("x");
        return 1;
    }

    public int concurrentNotFollowed() {
        ConcurrentHashMap<String, String> m = new ConcurrentHashMap<>();
        m.put("a", "b");
        return 1;
    }

    public int atomicNotFollowed() {
        AtomicInteger i = new AtomicInteger();
        i.incrementAndGet();
        return 1;
    }

    public int synced() {
        ArrayList<String> a = new ArrayList<>();
        synchronized (a) {
            a.add("x");
        }
        return 1;
    }

    public int usedAfter() {
        int n = new ArrayList<String>().size();
        return n;
    }

    public int sideEffects() {
        ArrayList<String> a = new ArrayList<>();
        a.add("x");
        System.out.println("done");
        return 1;
    }

    public int lambdaArgument() {
        ArrayList<String> a = new ArrayList<>();
        a.forEach(s -> System.out.println(s));
        return 1;
    }
}
