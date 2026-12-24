package nitpicker.host.load;

import java.io.IOException;
import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.nio.ByteBuffer;
import java.security.CodeSource;
import java.security.cert.Certificate;
import java.util.Optional;
import java.util.jar.JarFile;
import java.util.jar.Manifest;

record ToolClass(ByteBuffer code, Manifest manifest, CodeSource origin) {
  static ToolClass of(URL resource, String path, OpenJars jars) throws IOException {
    if (!"jar".equals(resource.getProtocol())) {
      return inFolder(resource, path);
    }
    Optional<OpenJars.Entry> known = jars.find(resource.toString(), path);
    return known.isPresent() ? inJar(known.get()) : inUnusualJar(resource);
  }

  private static ToolClass inFolder(URL resource, String path) throws IOException {
    String text = resource.toString();
    URL root = new URL(text.substring(0, text.length() - path.length()));
    try (InputStream in = resource.openStream()) {
      return read(in, new Manifest(), root);
    }
  }

  private static ToolClass inJar(OpenJars.Entry found) throws IOException {
    JarFile jar = found.jar();
    try (InputStream in = jar.getInputStream(found.entry())) {
      return read(
          in, Optional.ofNullable(jar.getManifest()).orElseGet(Manifest::new), found.location());
    }
  }

  private static ToolClass inUnusualJar(URL resource) throws IOException {
    JarURLConnection connection = (JarURLConnection) resource.openConnection();
    try (InputStream in = connection.getInputStream()) {
      return read(
          in,
          Optional.ofNullable(connection.getManifest()).orElseGet(Manifest::new),
          connection.getJarFileURL());
    }
  }

  private static ToolClass read(InputStream in, Manifest manifest, URL location)
      throws IOException {
    return new ToolClass(
        ByteBuffer.wrap(ExitRewriter.rewrite(in.readAllBytes())),
        manifest,
        new CodeSource(location, (Certificate[]) null));
  }
}
