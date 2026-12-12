package p;

import java.util.ArrayList;
import java.util.List;

class Anon {
    void casts() {
        Object a = (Object) new Object() {};
        Runnable r = (Runnable) new Runnable() { public void run() {} };
        Thread t = (Thread) new Thread() {};
        List<String> b = (ArrayList<String>) new ArrayList<String>() {};
        var v = new Object() { int y; };
        Object h = (Object) v;
        Object w = new Object();
        Object k = (Object) w;
        var s = "text";
        String u = (String) s;
    }
}
