package moo.agent;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;

public final class AgentSettingsTest {
    public static void main(String[] args) throws Exception {
        AgentSettings defaults = AgentSettings.disabled();
        check(!defaults.aimEnabled && !defaults.jumpEnabled, "defaults must be disabled");

        AgentSettings enabled = AgentSettings.parse("{\"mod_aim_assist\":true,"
                + "\"aim_modo\":\"human\",\"aim_human_fov\":27,"
                + "\"aim_human_alcance\":42,\"mod_jump_reset\":true,"
                + "\"jump_reset_delay_ms\":100,\"jump_reset_max_wait_ms\":80}");
        check(enabled.aimEnabled && enabled.jumpEnabled, "switches must be read");
        check(enabled.aimMode == 2, "human mode must be selected");
        check(Arrays.equals(enabled.aim, new int[]{27, 42, 25, 18, 110, 18}),
                "human settings must use configured values and defaults");
        check(enabled.jumpDelayMs == 80 && enabled.jumpMaxWaitMs == 80,
                "jump delay must not exceed maximum wait");

        AgentSettings silent = AgentSettings.parse("{\"mod_aim_assist\":true,"
                + "\"aim_modo\":\"silent\"}");
        check(!silent.aimEnabled, "silent mode must not move the camera");

        AgentSettings clamped = AgentSettings.parse("{\"aim_normal_fov\":999,"
                + "\"aim_normal_yaw\":-4,\"jump_reset_max_wait_ms\":99999}");
        check(clamped.aim[0] == 90 && clamped.aim[2] == 1,
                "aim settings must be clamped");
        check(clamped.jumpMaxWaitMs == 2000, "jump wait must be clamped");

        boolean rejected = false;
        try {
            AgentSettings.parse("not-json");
        } catch (IllegalArgumentException expected) {
            rejected = true;
        }
        check(rejected, "non-object config must be rejected");

        String originalOverride = System.getProperty("mooclient.config");
        String originalSessionOverride = System.getProperty("mooclient.session");
        Path isolatedConfig = Files.createTempFile("moo-agent-settings-", ".json");
        Path isolatedSession = Files.createTempFile("moo-agent-session-", ".status");
        try {
            Files.write(isolatedConfig, "{\"mod_aim_assist\":true}"
                    .getBytes(StandardCharsets.UTF_8));
            System.setProperty("mooclient.config", isolatedConfig.toString());
            System.setProperty("mooclient.session", isolatedSession.toString());
            Files.write(isolatedSession, ("active=1\npid=42\nupdated_ms="
                    + System.currentTimeMillis() + "\n").getBytes(StandardCharsets.UTF_8));
            AgentSettings.Watcher watcher = AgentSettings.Watcher.local();
            check(watcher.refresh(0).aimEnabled, "config override must be read");
            Files.write(isolatedConfig, "{\"mod_aim_assist\":false}"
                    .getBytes(StandardCharsets.UTF_8));
            check(!watcher.refresh(100).aimEnabled, "config override must reload");
            Files.write(isolatedConfig, "{\"mod_aim_assist\":true,\"mod_jump_reset\":true}"
                    .getBytes(StandardCharsets.UTF_8));
            Files.write(isolatedSession, "active=0\npid=42\nupdated_ms=100\n"
                    .getBytes(StandardCharsets.UTF_8));
            AgentSettings inactive = watcher.refresh(200);
            check(!inactive.aimEnabled && !inactive.jumpEnabled,
                    "modules must stop when MooClient is not selected");
            check(AgentSettings.Watcher.validSession(
                    "active=1\npid=42\nupdated_ms=9999\n", 10000),
                    "fresh selected session must be valid");
            check(!AgentSettings.Watcher.validSession(
                    "active=1\npid=42\nupdated_ms=7000\n", 10000),
                    "stale session must expire");
            check(!AgentSettings.Watcher.validSession(
                    "active=1\npid=42\npid=43\nupdated_ms=9999\n", 10000),
                    "duplicate session fields must be rejected");
        } finally {
            if (originalOverride == null) {
                System.clearProperty("mooclient.config");
            } else {
                System.setProperty("mooclient.config", originalOverride);
            }
            if (originalSessionOverride == null) {
                System.clearProperty("mooclient.session");
            } else {
                System.setProperty("mooclient.session", originalSessionOverride);
            }
            Files.deleteIfExists(isolatedConfig);
            Files.deleteIfExists(isolatedSession);
        }
        System.out.println("Agent settings test passed");
    }

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
}
