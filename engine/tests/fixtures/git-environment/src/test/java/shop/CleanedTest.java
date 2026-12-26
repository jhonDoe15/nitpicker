package shop;

import java.io.File;
import java.util.Map;

class CleanedTest {
    void git(File dir) throws Exception {
        ProcessBuilder builder = new ProcessBuilder("git", "init").directory(dir);
        Map<String, String> environment = builder.environment();
        environment.clear();
        environment.put("PATH", "/usr/bin");
        builder.start();
    }
}
