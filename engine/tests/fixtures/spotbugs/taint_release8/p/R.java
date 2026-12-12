package p;
import java.nio.file.Files;
import java.nio.file.Paths;
public class R {
    private static boolean exists(final String path) {
        return Files.exists(Paths.get(path));
    }
    public static boolean in() {
        return in("");
    }
    static boolean in(final String prefix) {
        return exists(prefix + ".dockerenv");
    }
    private static boolean exists2(final String path) {
        return Files.exists(Paths.get(path));
    }
    public static boolean direct() {
        return exists2("" + ".dockerenv");
    }
    private static boolean exists3(final String path) {
        return Files.exists(Paths.get(path));
    }
    static boolean viaParam(final String prefix) {
        return exists3(prefix + "x");
    }
    public static boolean callsViaParamWithParam(String q) {
        return viaParam(q);
    }
}
