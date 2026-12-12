package p;

import java.io.*;

public class Closer {
    <C extends Closeable> C register(C c) {
        return c;
    }
}
