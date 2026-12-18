import java.io.*;
class Append {
    void write(String name, File file, boolean flag) throws IOException {
        new ObjectOutputStream(new FileOutputStream(name, true));
        new ObjectOutputStream(new FileOutputStream(file, true));
        new ObjectOutputStream(new BufferedOutputStream(new FileOutputStream(file, true)));
        boolean append = true;
        OutputStream stream = new FileOutputStream(name, append);
        OutputStream alias = stream;
        new ObjectOutputStream(alias);
        stream = new FileOutputStream(name, false);
        new ObjectOutputStream(stream);
        new ObjectOutputStream(new FileOutputStream(file, flag));
        new ObjectOutputStream(new FileOutputStream(file));
        new ObjectOutputStream(new BufferedOutputStream(new FileOutputStream(file, true), 1024));
        new ObjectOutputStream(new DataOutputStream(new FileOutputStream(file, true)));
        try (OutputStream out = new FileOutputStream(file, true)) {
            new ObjectOutputStream(out);
        }
    }
}
