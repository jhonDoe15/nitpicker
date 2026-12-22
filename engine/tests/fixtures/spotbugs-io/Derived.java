import java.io.*;
class Derived extends ObjectOutputStream {
    Derived(File file) throws IOException {
        super(new FileOutputStream(file, true));
    }

    Derived(File file, boolean flag) throws IOException {
        super(new FileOutputStream(file, flag));
    }
}
