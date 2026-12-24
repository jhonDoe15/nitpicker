package shop;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

class TempRepo {
    final Path dir = Files.createTempDirectory("repo");

    void git(String... args) throws Exception {
        List<String> command = new ArrayList<>(List.of("git"));
        command.addAll(List.of(args));
        new ProcessBuilder(command).directory(dir.toFile()).start();
    }
}
