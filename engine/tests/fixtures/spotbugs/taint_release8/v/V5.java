package v;
import java.nio.file.Files;
import java.nio.file.Paths;
public class V5 {
    private static boolean fileExists(final String path) { return Files.exists(Paths.get(path)); }
    public static boolean inContainer() { return fileExists("" + ".dockerenv") || fileExists("" + "run/.containerenv"); }
}
