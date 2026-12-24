package nitpicker.host;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.attribute.FileTime;
import java.util.List;

final class HostFiles {
  private static final String SOCKET = ".sock";
  private static final String READY = ".ready";
  private static final String BUSY = ".busy";

  private final Path directory;
  private final String key;

  HostFiles(Path directory, String key) {
    this.directory = directory;
    this.key = key;
  }

  Path socket() {
    return file(SOCKET);
  }

  boolean directoryExists() {
    return Files.exists(directory);
  }

  void announce(long process) throws IOException {
    Path staging = file(".ready.tmp");
    Files.writeString(staging, Long.toString(process), StandardCharsets.UTF_8);
    Files.move(staging, file(READY), StandardCopyOption.REPLACE_EXISTING);
  }

  void jobStarted() throws IOException {
    Files.writeString(file(BUSY), "1");
  }

  void jobEnded() throws IOException {
    Files.deleteIfExists(file(BUSY));
  }

  void touch() {
    try {
      Files.setLastModifiedTime(file(READY), FileTime.fromMillis(System.currentTimeMillis()));
    } catch (IOException removed) {
      return;
    }
  }

  void delete() {
    List.of(SOCKET, READY, BUSY).forEach(this::deleteQuietly);
  }

  private void deleteQuietly(String suffix) {
    try {
      Files.deleteIfExists(file(suffix));
    } catch (IOException kept) {
      return;
    }
  }

  private Path file(String suffix) {
    return directory.resolve(key + suffix);
  }
}
