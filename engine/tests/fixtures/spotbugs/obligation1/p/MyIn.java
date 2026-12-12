package p;

import java.io.*;

public class MyIn extends FileInputStream {
    public MyIn(File f) throws IOException {
        super(f);
    }
}
