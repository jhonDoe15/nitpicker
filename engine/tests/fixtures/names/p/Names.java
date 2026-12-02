package p;

import q.Unknown;

class Names {
    void unresolved(Object o) {
        zz.x.y();
        int v = zz.x.y;
        zz.x.y = 1;
        Unknown.run();
        Local.run();
        S.length();
        if (o instanceof String s) {
            s.length();
        }
        S.length();
    }

    static class Local {
        static void run() {}
    }
}
