package moo.agent;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;

public final class AgentSettingsTest {
    public static void main(String[] args) throws Exception {
        AgentSettings defaults = AgentSettings.disabled();
        check(!defaults.aimEnabled && !defaults.jumpEnabled, "defaults must be disabled");
        checkDelayLimits(defaults, 1, 1, 0, 0);
        checkDelayLimits(AgentSettings.parse("{}", 0), 1, 1, 0, 0);
        checkDelayLimits(AgentSettings.parse("{\"visual_fast_place_ticks\":2,\"visual_fast_mine_ticks\":3,"
                + "\"visual_no_hit_delay_ticks\":7,\"visual_no_use_delay_ticks\":1}", 0), 2, 3, 7, 1);
        checkDelayLimits(AgentSettings.parse("{\"visual_fast_place_ticks\":0,\"visual_fast_mine_ticks\":-1,"
                + "\"visual_no_hit_delay_ticks\":-1,\"visual_no_use_delay_ticks\":-4}", 0), 1, 1, 0, 0);
        checkDelayLimits(AgentSettings.parse("{\"visual_fast_place_ticks\":5,\"visual_fast_mine_ticks\":6,"
                + "\"visual_no_hit_delay_ticks\":11,\"visual_no_use_delay_ticks\":5}", 0), 4, 5, 10, 4);
        checkDelayLimits(AgentSettings.parse("{\"visual_fast_place_ticks\":false,\"visual_fast_mine_ticks\":\"3\","
                + "\"visual_no_hit_delay_ticks\":true,\"visual_no_use_delay_ticks\":999999999999}", 0),
                1, 1, 0, 0);

        AgentSettings enabled = AgentSettings.parse("{\"mod_aim_assist\":true,"
                + "\"aim_modo\":\"human\",\"aim_human_fov\":27,"
                + "\"aim_human_alcance\":42,\"mod_jump_reset\":true,"
                + "\"jump_reset_delay_ms\":100,\"jump_reset_max_wait_ms\":80}", 3);
        check(enabled.aimEnabled && enabled.jumpEnabled, "HUD permissions must be read");
        check(enabled.fullbrightBrightness == 1000 && enabled.antiDebuffReduction == 100, "visual defaults");
        check(!enabled.trajectoriesGhost && enabled.fullbrightFadeMs == 0, "ghost and fade default off");
        AgentSettings ghost = AgentSettings.parse("{\"visual_trajectories_ghost\":1,"
                + "\"visual_fullbright_fade_ms\":850}", 0);
        check(ghost.trajectoriesGhost && ghost.fullbrightFadeMs == 850, "ghost or fade missing");
        AgentSettings visual = AgentSettings.parse("{\"visual_fullbright_brightness\":375,"
                + "\"visual_anti_debuff_reduction\":45}", 65L << 4);
        check(visual.fullbrightBrightness == 375 && visual.antiDebuffReduction == 45
                && visual.modules == 65, "visual configuration");
        AgentSettings low = AgentSettings.parse("{\"visual_fullbright_brightness\":0,"
                + "\"visual_anti_debuff_reduction\":-1,\"visual_fullbright_fade_ms\":-1}", 0);
        AgentSettings high = AgentSettings.parse("{\"visual_fullbright_brightness\":1001,"
                + "\"visual_anti_debuff_reduction\":300,\"visual_fullbright_fade_ms\":2500}", 0);
        check(low.fullbrightBrightness == 100 && low.antiDebuffReduction == 10
                && high.fullbrightBrightness == 1000 && high.antiDebuffReduction == 100
                && high.fullbrightFadeMs == 2000 && low.fullbrightFadeMs == 0,
                "visual limits");
        check(enabled.jumpChance == 100 && enabled.jumpAccuracyMin == 100
                && enabled.jumpAccuracyMax == 100, "defaults must preserve existing timing");
        check(enabled.aimMode == 2, "human mode must be selected");
        check(Arrays.equals(enabled.aim, new int[]{27, 42, 25, 18, 110, 18}),
                "human settings must use configured values and defaults");
        check(enabled.jumpDelayMs == 80 && enabled.jumpMaxWaitMs == 80,
                "jump delay must not exceed maximum wait");

        AgentSettings silent = AgentSettings.parse("{\"mod_aim_assist\":true,"
                + "\"aim_modo\":\"silent\",\"aim_silent_fov\":71,\"aim_silent_alcance\":32}", 1);
        check(silent.aimEnabled && silent.aimMode == 1 && !silent.jumpEnabled
                && silent.aim[0] == 71 && silent.aim[1] == 32, "silent must use its own settings");
        check(!AgentSettings.parse("{\"aim_modo\":\"silent\",\"mod_aim_assist\":true}", 0)
                .aimEnabled, "silent requires the active HUD");

        AgentSettings clamped = AgentSettings.parse("{\"aim_normal_fov\":999,"
                + "\"aim_normal_yaw\":-4,\"jump_reset_max_wait_ms\":99999,"
                + "\"jump_reset_chance_pct\":-5,\"jump_reset_accuracy_min_pct\":92,"
                + "\"jump_reset_accuracy_max_pct\":70}", 0);
        check(clamped.aim[0] == 90 && clamped.aim[2] == 1,
                "aim settings must be clamped");
        check(clamped.jumpMaxWaitMs == 2000, "jump wait must be clamped");
        check(clamped.jumpChance == 0 && clamped.jumpAccuracyMin == 70
                && clamped.jumpAccuracyMax == 70, "percentage limits must be enforced");

        boolean rejected = false;
        try {
            AgentSettings.parse("not-json", 3);
        } catch (IllegalArgumentException expected) {
            rejected = true;
        }
        check(rejected, "non-object config must be rejected");

        String originalOverride = System.getProperty("mooclient.config");
        String originalSessionOverride = System.getProperty("mooclient.session");
        Path isolatedConfig = Files.createTempFile("moo-agent-settings-", ".json");
        Path isolatedSession = Files.createTempFile("moo-agent-session-", ".status");
        try {
            Files.write(isolatedConfig, "{\"mod_aim_assist\":true,\"mod_jump_reset\":true}"
                    .getBytes(StandardCharsets.UTF_8));
            System.setProperty("mooclient.config", isolatedConfig.toString());
            System.setProperty("mooclient.session", isolatedSession.toString());
            AgentSettings.Watcher watcher = AgentSettings.Watcher.local();
            AgentSettings empty = watcher.refresh(0, 1234);
            check(!empty.aimEnabled && !empty.jumpEnabled, "legacy switches must never enable modules");
            Files.write(isolatedSession, ("active=1\npid=42\nupdated_ms="
                    + System.currentTimeMillis() + "\n").getBytes(StandardCharsets.UTF_8));
            check(!watcher.refresh(100, 1234).aimEnabled, "a legacy session must not enable aim");
            Files.write(isolatedConfig, ("{\"mod_aim_assist\":false,\"mod_jump_reset\":false,"
                    + "\"jump_reset_chance_pct\":39,\"jump_reset_accuracy_min_pct\":22,"
                    + "\"jump_reset_accuracy_max_pct\":67}").getBytes(StandardCharsets.UTF_8));
            Files.write(isolatedSession, session(System.currentTimeMillis(), 1234, 1, 0)
                    .getBytes(StandardCharsets.UTF_8));
            AgentSettings aiming = watcher.refresh(110, 1234);
            check(aiming.aimEnabled && !aiming.jumpEnabled, "only aim is armed");
            check(aiming.jumpChance == 39 && aiming.jumpAccuracyMin == 22
                    && aiming.jumpAccuracyMax == 67, "custom percentages must be read");
            Files.write(isolatedSession, session(System.currentTimeMillis(), 1234, 0, 1)
                    .getBytes(StandardCharsets.UTF_8));
            AgentSettings jumping = watcher.refresh(115, 1234);
            check(!jumping.aimEnabled && jumping.jumpEnabled, "switch changes must apply immediately");
            check(!watcher.refresh(116, 1235).jumpEnabled, "restarted game must be disabled");
            check(watcher.refresh(117, 1234).jumpEnabled, "session must only apply to its game");
            Files.write(isolatedSession, "active=0\n".getBytes(StandardCharsets.UTF_8));
            AgentSettings inactive = watcher.refresh(118, 1234);
            check(!inactive.aimEnabled && !inactive.jumpEnabled, "close must revoke immediately");
            Files.write(isolatedSession, session(System.currentTimeMillis(), 1234, 1, 1)
                    .getBytes(StandardCharsets.UTF_8));
            check(watcher.refresh(120, 1234).aimEnabled, "fresh session must be read");
            Files.delete(isolatedSession);
            check(!watcher.refresh(121, 1234).aimEnabled, "missing session must stop aim");

            String valid = session(9999, 1234, 1, 1);
            String movement = session(9999, 1234, 0, 0).replace("updated_ms=",
                    "sprint=1\nno_jump_delay=1\nupdated_ms=");
            long moving = AgentSettings.Watcher.permissions(movement, 10000, 1234);
            String extended = movement.replace("updated_ms=", "modules=1073741825\nupdated_ms=");
            AgentSettings extras = AgentSettings.parse("{}", AgentSettings.Watcher.permissions(extended, 10000, 1234));
            check(extras.modules == 1073741825 && extras.sprintEnabled, "high and low module bits");
            long timer = AgentSettings.Watcher.permissions(extended.replace("1073741825", "2147483649"), 10000, 1234);
            AgentSettings clock = AgentSettings.parse("{\"visual_timer_percent\":72}", timer);
            check(clock.modules == (Integer.MIN_VALUE | 1) && clock.timerPercent == 72, "unsigned timer flag");
            check(AgentSettings.disabled().timerPercent == 100, "inactive timer");
            for (String invalid : new String[]{"-1", "4294967296", "no", "2\nmodules=1"}) {
                check(AgentSettings.Watcher.permissions(extended.replace("1073741825", invalid), 10000, 1234)
                        == 0, "invalid module permission");
            }
            AgentSettings controls = AgentSettings.parse("{}", moving);
            check(controls.sprintEnabled && controls.noJumpDelayEnabled && !controls.aimEnabled
                    && !controls.jumpEnabled, "independent movement toggles");
            check(AgentSettings.Watcher.permissions(movement, 10750, 1234) == 0, "expired movement");
            check(AgentSettings.Watcher.permissions(movement.replace("sprint=1\n", ""), 10000, 1234)
                    == 0, "partial movement permissions rejected");
            check(AgentSettings.Watcher.permissions(movement.replace("no_jump_delay=1", "no_jump_delay=0"),
                    10000, 1234) == 4, "sprint alone");
            check(AgentSettings.Watcher.permissions(movement.replace("sprint=1", "sprint=0"),
                    10000, 1234) == 8, "jump delay alone");
            check(AgentSettings.Watcher.permissions(valid, 10000, 1234) == 3, "fresh HUD");
            check(AgentSettings.Watcher.permissions(valid, 10750, 1234) == 0, "expired HUD");
            check(AgentSettings.Watcher.permissions(valid, 9998, 1234) == 0, "future HUD");
            check(AgentSettings.Watcher.permissions(valid + "aim=1\n", 10000, 1234) == 0,
                    "duplicate session fields must be rejected");
            check(AgentSettings.Watcher.permissions(valid.replace("pid=42", "pid=0"), 10000, 1234) == 0,
                    "missing owner must be rejected");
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

    private static String session(long updated, long pid, int aim, int jump) {
        return "active=1\npid=42\ngame_pid=" + pid + "\naim=" + aim + "\njump=" + jump
                + "\nupdated_ms=" + updated + "\n";
    }

    private static void checkDelayLimits(AgentSettings settings, int place, int mine, int miss, int use) {
        AgentSettings.DelayLimits limits = settings.delays;
        check(limits.place == place && limits.mine == mine && limits.miss == miss && limits.use == use,
                "unexpected delay limits");
        check(settings.modules == 0, "a saved delay must not enable any module");
    }

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
}
