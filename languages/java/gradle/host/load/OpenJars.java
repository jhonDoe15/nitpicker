package nitpicker.host.load;

import java.io.File;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.net.URI;
import java.net.URISyntaxException;
import java.net.URL;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.ConcurrentHashMap;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import java.util.zip.ZipFile;

final class OpenJars {
  private static final String PREFIX = "jar:";
  private static final String ENTRY = "!/";

  private final Map<String, Optional<OpenJar>> open = new ConcurrentHashMap<>();

  record Entry(JarFile jar, JarEntry entry, URL location) {}

  private record OpenJar(JarFile file, URL location) {
    Optional<Entry> find(String path) {
      return Optional.ofNullable(file.getJarEntry(path))
          .map(entry -> new Entry(file, entry, location));
    }
  }

  Optional<Entry> find(String resource, String path) throws IOException {
    if (!(resource.startsWith(PREFIX + "file:") && resource.endsWith(ENTRY + path))) {
      return Optional.empty();
    }
    String location =
        resource.substring(PREFIX.length(), resource.length() - path.length() - ENTRY.length());
    return jarAt(location).flatMap(jar -> jar.find(path));
  }

  private Optional<OpenJar> jarAt(String location) throws IOException {
    try {
      return open.computeIfAbsent(location, OpenJars::openedJar);
    } catch (UncheckedIOException unreadable) {
      throw new IOException(location, unreadable);
    }
  }

  private static Optional<OpenJar> openedJar(String location) {
    try {
      URI uri = new URI(location);
      JarFile file = new JarFile(new File(uri), false, ZipFile.OPEN_READ, Runtime.version());
      return Optional.of(new OpenJar(file, uri.toURL()));
    } catch (URISyntaxException | IllegalArgumentException unusual) {
      return Optional.empty();
    } catch (IOException unreadable) {
      throw new UncheckedIOException(unreadable);
    }
  }

  void close() {
    for (Optional<OpenJar> jar : open.values()) {
      jar.ifPresent(OpenJars::closeQuietly);
    }
    open.clear();
  }

  private static void closeQuietly(OpenJar jar) {
    try {
      jar.file().close();
    } catch (IOException nothingWasWritten) {
      return;
    }
  }
}
