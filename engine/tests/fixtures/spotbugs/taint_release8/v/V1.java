package v;
import java.nio.file.Files;
import java.nio.file.Paths;
public class V1 {
    private static boolean fileExists(final String path) { return Files.exists(Paths.get(path)); }
    public static Boolean inContainer() { return inContainer(""); }
    static boolean inContainer(final String dirPrefix) { return fileExists(dirPrefix + ".dockerenv") || fileExists(dirPrefix + "run/.containerenv"); }
}
