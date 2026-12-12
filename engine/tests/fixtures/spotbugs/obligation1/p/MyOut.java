package p;

import java.io.*;

public class MyOut extends FileOutputStream {
    public MyOut(File f) throws IOException {
        super(f);
    }
}
