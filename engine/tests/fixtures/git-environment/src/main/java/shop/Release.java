package shop;

import java.io.File;

class Release {
    void tag(File repository) throws Exception {
        new ProcessBuilder("git", "tag", "v1").directory(repository).start();
    }
}
