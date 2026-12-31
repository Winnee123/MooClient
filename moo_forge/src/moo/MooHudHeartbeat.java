package moo;

import java.io.IOException;
import java.lang.management.ManagementFactory;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;

/** Current state of MooClient's external Win32 click menu for this game PID. */
final class MooHudHeartbeat {
    private static final long MAX_AGE_MS = 400;
    private final Path path;

    MooHudHeartbeat(Path path) { this.path = path; }

    static MooHudHeartbeat local() {
        String appData = System.getenv("APPDATA");
        Path root = appData == null || appData.isEmpty()
                ? Paths.get(System.getProperty("user.home")) : Paths.get(appData);
        String pid = ManagementFactory.getRuntimeMXBean().getName().split("@", 2)[0];
        return new MooHudHeartbeat(root.resolve("MooClient").resolve("hud-" + pid + ".state"));
    }

    boolean isMenuOpen() {
        try {
            if (!Files.isRegularFile(path) || Files.size(path) != 1) return false;
            long age = System.currentTimeMillis() - Files.getLastModifiedTime(path).toMillis();
            if (age < -100 || age > MAX_AGE_MS) return false;
            byte[] value = Files.readAllBytes(path);
            return value.length == 1 && value[0] == '1';
        } catch (IOException | SecurityException error) {
            return false;
        }
    }
}
