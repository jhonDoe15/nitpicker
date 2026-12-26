import java.io.*;
class Anonymous {
    void write(File file) throws IOException {
        new ObjectOutputStream(new FileOutputStream(file.getPath(), true)) { };
        new ObjectOutputStream(new FileOutputStream(file, true));
    }
}
