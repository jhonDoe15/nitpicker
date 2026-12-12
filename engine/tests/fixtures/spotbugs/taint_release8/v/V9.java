package v;
import java.nio.file.Files;
import java.nio.file.Paths;
public class V9 {
    private static boolean fileExists(final String path) { return Files.exists(Paths.get(path)); }
    public static boolean inContainer() { return inContainer(""); }
    static boolean inContainer(final String dirPrefix) { fileExists(dirPrefix + "a"); return fileExists(dirPrefix + "b"); }
}
