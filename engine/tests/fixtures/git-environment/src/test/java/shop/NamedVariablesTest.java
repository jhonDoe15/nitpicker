package shop;

import java.io.File;

class NamedVariablesTest {
    void git(File dir) throws Exception {
        ProcessBuilder builder = new ProcessBuilder("git", "init").directory(dir);
        builder.environment().put("GIT_DIR", new File(dir, ".git").getPath());
        builder.start();
    }
}
