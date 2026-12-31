package moo;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.FileTime;

public final class MooHudHeartbeatTest {
    private MooHudHeartbeatTest() {}

    public static void main(String[] args) throws Exception {
        Path file = Files.createTempFile("moo-hud-heartbeat", ".state");
        MooHudHeartbeat heartbeat = new MooHudHeartbeat(file);
        try {
            Files.write(file, "1".getBytes(StandardCharsets.UTF_8));
            check(heartbeat.isMenuOpen(), "Fresh open menu");
            Files.write(file, "0".getBytes(StandardCharsets.UTF_8));
            check(!heartbeat.isMenuOpen(), "Fresh closed menu");
            Files.write(file, "1".getBytes(StandardCharsets.UTF_8));
            Files.setLastModifiedTime(file, FileTime.fromMillis(System.currentTimeMillis() - 2000));
            check(!heartbeat.isMenuOpen(), "Stale menu must not block the mod");
            Files.write(file, "11".getBytes(StandardCharsets.UTF_8));
            check(!heartbeat.isMenuOpen(), "Malformed heartbeat must be ignored");
            Files.delete(file);
            check(!heartbeat.isMenuOpen(), "Missing HUD must not block the mod");
        } finally {
            Files.deleteIfExists(file);
        }
    }

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
}
