package moo;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;

public final class MooSettingsTest {
    private MooSettingsTest() {}

    public static void main(String[] args) throws Exception {
        MooSettings human = MooSettings.parse("{\"mod_aim_assist\":true,"
                + "\"mod_jump_reset\":true,\"aim_modo\":\"human\","
                + "\"aim_human_fov\":999,\"aim_human_reaccion\":125,"
                + "\"jump_reset_delay_ms\":75,\"jump_reset_max_wait_ms\":220}");
        check(human.aimEnabled && human.jumpEnabled, "Both modules should be enabled");
        check(human.aimMode == 2 && human.aim[0] == 90 && human.aim[4] == 125,
                "Human settings should be selected and clamped");
        check(human.jumpDelayMs == 75 && human.jumpMaxWaitMs == 220,
                "JumpReset settings should be read");

        MooSettings oldSilent = MooSettings.parse("{\"aim_modo\":\"silent\","
                + "\"aim_normal_yaw\":12,\"mod_aim_assist\":true}");
        check(oldSilent.aimMode == 0 && oldSilent.aim[2] == 12,
                "Old Silent configs should use camera Normal mode");
        check(!human.sameAimConfiguration(oldSilent), "Changed aim settings need reconfiguration");
        MooSettings invalidWait = MooSettings.parse("{\"jump_reset_delay_ms\":500,"
                + "\"jump_reset_max_wait_ms\":100}");
        check(invalidWait.jumpDelayMs == 100, "Jump delay cannot exceed max wait");

        Path file = Files.createTempFile("moo-settings-test", ".json");
        try {
            Files.delete(file);
            MooSettings.Watcher watcher = new MooSettings.Watcher(file);
            check(!watcher.refresh(0).aimEnabled, "Missing config must disable modules");
            Files.write(file, "{\"mod_aim_assist\":true}".getBytes(StandardCharsets.UTF_8));
            check(!watcher.refresh(99).aimEnabled, "Watcher should honor read interval");
            check(watcher.refresh(100).aimEnabled, "Watcher should pick up new config");
            Files.write(file, "not json".getBytes(StandardCharsets.UTF_8));
            check(!watcher.refresh(200).aimEnabled, "Malformed config must disable modules");
        } finally {
            Files.deleteIfExists(file);
        }
    }

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
}
