package nitpicker.errorprone.sources;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.jar.JarFile;
import java.util.jar.Manifest;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import nitpicker.errorprone.arguments.Options;

public final class LombokConfig {
  private static final Pattern ADD_SUPPRESS_WARNINGS =
      Pattern.compile("(?m)^\\s*lombok\\.addSuppressWarnings\\s*=\\s*(\\w+)");
  private static final Pattern STOP_BUBBLING =
      Pattern.compile("(?m)^\\s*config\\.stopBubbling\\s*=\\s*true\\b");

  private LombokConfig() {}

  public static List<String> unsuppressed(List<String> sources) throws IOException {
    Map<Path, Boolean> directories = new HashMap<>();
    List<String> unsuppressed = new ArrayList<>();
    for (String source : sources) {
      Path directory = Path.of(source).toAbsolutePath().resolveSibling("");
      if (!directories.containsKey(directory)) {
        directories.put(directory, unsuppressedIn(directory));
      }
      if (directories.get(directory)) {
        unsuppressed.add(source);
      }
    }
    return unsuppressed;
  }

  private static boolean unsuppressedIn(Path directory) throws IOException {
    for (Path current = directory; current != null; current = current.getParent()) {
      Path config = current.resolve("lombok.config");
      String text =
          Files.isRegularFile(config)
              ? new String(Files.readAllBytes(config), StandardCharsets.UTF_8)
              : "";
      Matcher setting = ADD_SUPPRESS_WARNINGS.matcher(text);
      if (setting.find()) {
        return "false".equalsIgnoreCase(setting.group(1));
      }
      if (STOP_BUBBLING.matcher(text).find()) {
        return false;
      }
    }
    return false;
  }

  public static boolean onPath(List<String> options) {
    return Options.value(options, Options.PROCESSOR_PATH).stream()
        .flatMap(path -> Options.pathEntries(path).stream())
        .filter(entry -> entry.endsWith(".jar"))
        .map(Path::of)
        .filter(Files::isRegularFile)
        .anyMatch(LombokConfig::isLombok);
  }

  private static boolean isLombok(Path entry) {
    try (JarFile jar = new JarFile(entry.toFile())) {
      Manifest manifest = jar.getManifest();
      return manifest != null && manifest.getMainAttributes().getValue("Lombok-Version") != null;
    } catch (IOException unreadable) {
      return false;
    }
  }
}
