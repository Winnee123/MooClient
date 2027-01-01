package moo.agent;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** The small, flat subset of the HUD configuration used by the game bridge. */
final class AgentSettings {
    private static final Pattern ENTRY = Pattern.compile(
            "\"([a-zA-Z0-9_]+)\"\\s*:\\s*(\"[^\"\\\\]*\"|-?[0-9]+|true|false)");

    final boolean aimEnabled;
    final boolean jumpEnabled;
    final boolean sprintEnabled, noJumpDelayEnabled;
    final int modules;
    final int aimMode;
    final int[] aim; // fov, range in tenths, yaw, pitch, reaction, variation
    final int jumpDelayMs;
    final int jumpMaxWaitMs;
    final int jumpChance, jumpAccuracyMin, jumpAccuracyMax;
    final int fullbrightBrightness, antiDebuffReduction, fullbrightFadeMs;
    final boolean trajectoriesGhost;
    final DelayLimits delays;
    final ModuleOptions modulesConfig;
    final int timerPercent;

    /** Caps on ticks already remaining. The upper bounds preserve ordinary game timing. */
    static final class DelayLimits {
        static final DelayLimits DEFAULTS = new DelayLimits(Collections.emptyMap());
        final int place, mine, miss, use;

        private DelayLimits(Map<String, String> values) {
            place = number(values, "visual_fast_place_ticks", 1, 1, 4);
            mine = number(values, "visual_fast_mine_ticks", 1, 1, 5);
            miss = number(values, "visual_no_hit_delay_ticks", 0, 0, 10);
            use = number(values, "visual_no_use_delay_ticks", 0, 0, 4);
        }
    }

    private AgentSettings(long permissions, int aimMode,
                          int[] aim, int jumpDelayMs, int jumpMaxWaitMs,
                          int jumpChance, int jumpAccuracyMin, int jumpAccuracyMax,
                          int fullbrightBrightness, int antiDebuffReduction, int fullbrightFadeMs,
                          boolean trajectoriesGhost, DelayLimits delays, int timerPercent, ModuleOptions modulesConfig) {
        this.modulesConfig = modulesConfig;
        this.aimEnabled = (permissions & 1) != 0;
        this.jumpEnabled = (permissions & 2) != 0;
        this.sprintEnabled = (permissions & 4) != 0;
        this.modules = (int) (permissions >>> 4);
        this.noJumpDelayEnabled = (permissions & 8) != 0;
        this.aimMode = aimMode;
        this.aim = aim;
        this.jumpDelayMs = jumpDelayMs;
        this.jumpMaxWaitMs = jumpMaxWaitMs;
        this.jumpChance = jumpChance;
        this.jumpAccuracyMin = jumpAccuracyMin;
        this.jumpAccuracyMax = jumpAccuracyMax;
        this.fullbrightBrightness = fullbrightBrightness;
        this.antiDebuffReduction = antiDebuffReduction;
        this.fullbrightFadeMs = fullbrightFadeMs;
        this.trajectoriesGhost = trajectoriesGhost;
        this.delays = delays;
        this.timerPercent = timerPercent;
    }

    static AgentSettings disabled() {
        return new AgentSettings(0, 0, new int[]{35, 45, 30, 20, 0, 0}, 0, 180, 100, 100, 100,
                1000, 100, 0, false, DelayLimits.DEFAULTS, 100, ModuleOptions.defaults());
    }

    static AgentSettings parse(String text, long permissions) {
        String trimmed = text.trim();
        if (!trimmed.startsWith("{") || !trimmed.endsWith("}")) {
            throw new IllegalArgumentException("Expected a configuration object");
        }
        Map<String, String> values = new HashMap<>();
        Matcher matcher = ENTRY.matcher(trimmed);
        while (matcher.find()) values.put(matcher.group(1), matcher.group(2));

        boolean human = "\"human\"".equals(values.get("aim_modo"));
        boolean silent = "\"silent\"".equals(values.get("aim_modo"));
        int mode = human ? 2 : silent ? 1 : 0;
        String prefix = human ? "aim_human_" : silent ? "aim_silent_" : "aim_normal_";
        int[] defaults = human
                ? new int[]{24, 40, 25, 18, 110, 18}
                : silent ? new int[]{25, 40, 100, 100, 0, 0}
                : new int[]{35, 45, 30, 20, 0, 0};
        int[] settings = new int[]{
                number(values, prefix + "fov", defaults[0], 5, 90),
                number(values, prefix + "alcance", defaults[1], 10, 60),
                number(values, prefix + "yaw", defaults[2], 1, 100),
                number(values, prefix + "pitch", defaults[3], 1, 100),
                number(values, prefix + "reaccion", defaults[4], 0, 300),
                number(values, prefix + "variacion", defaults[5], 0, 50)
        };
        int maxWait = number(values, "jump_reset_max_wait_ms", 180, 0, 2000);
        int delay = Math.min(number(values, "jump_reset_delay_ms", 0, 0, 2000), maxWait);
        int chance = number(values, "jump_reset_chance_pct", 100, 0, 100);
        int max = number(values, "jump_reset_accuracy_max_pct", 100, 0, 100);
        int min = number(values, "jump_reset_accuracy_min_pct", 100, 0, max);
        // Saved mod_* flags from old launchers must never arm the bridge.
        return new AgentSettings(permissions, mode, settings, delay, maxWait,
                chance, Math.min(min, max), max,
                number(values, "visual_fullbright_brightness", 1000, 100, 1000),
                number(values, "visual_anti_debuff_reduction", 100, 10, 100),
                number(values, "visual_fullbright_fade_ms", 0, 0, 2000),
                number(values, "visual_trajectories_ghost", 0, 0, 1) != 0, new DelayLimits(values),
                number(values, "visual_timer_percent", 100, 25, 200), ModuleOptions.parse(values));
    }

    boolean sameAimConfiguration(AgentSettings other) {
        return other != null && aimMode == other.aimMode && Arrays.equals(aim, other.aim);
    }

    private static int number(Map<String, String> values, String key, int fallback,
                              int minimum, int maximum) {
        String value = values.get(key);
        if (value == null) return fallback;
        try {
            return Math.max(minimum, Math.min(maximum, Integer.parseInt(value)));
        } catch (NumberFormatException invalid) {
            return fallback;
        }
    }

    static final class Watcher {
        private static final int MAX_BYTES = 128 * 1024;
        private static final int MAX_LEASE_BYTES = 256;
        private static final long MAX_LEASE_AGE_MS = 750;
        private static final Pattern SESSION = Pattern.compile(
                "active=1\\r?\\npid=([0-9]+)\\r?\\ngame_pid=([0-9]+)\\r?\\n"
                + "aim=([01])\\r?\\njump=([01])\\r?\\n"
                + "(?:sprint=([01])\\r?\\nno_jump_delay=([01])\\r?\\n)?"
                + "(?:modules=([0-9]{1,10})\\r?\\n)?"
                + "updated_ms=([0-9]+)\\r?\\n?");
        private final Path path;
        private final Path sessionPath;
        private long nextReadMs;
        private String previous;
        private AgentSettings current = disabled();
        private long previousPermissions;

        private Watcher(Path path, Path sessionPath) {
            this.path = path;
            this.sessionPath = sessionPath;
        }

        static Watcher local() {
            String override = System.getProperty("mooclient.config");
            String appData = System.getenv("APPDATA");
            Path root = appData == null || appData.isEmpty()
                    ? Paths.get(System.getProperty("user.home")) : Paths.get(appData);
            String localAppData = System.getenv("LOCALAPPDATA");
            Path localRoot = localAppData == null || localAppData.isEmpty()
                    ? root : Paths.get(localAppData);
            String sessionOverride = System.getProperty("mooclient.session");
            Path configPath = override == null || override.trim().isEmpty()
                    ? root.resolve("MooClient").resolve("config.json")
                    : Paths.get(override).toAbsolutePath();
            Path leasePath = sessionOverride == null || sessionOverride.trim().isEmpty()
                    ? localRoot.resolve("MooClient").resolve("session.status")
                    : Paths.get(sessionOverride).toAbsolutePath();
            return new Watcher(configPath, leasePath);
        }

        AgentSettings refresh(long nowMs, long gamePid) {
            long permissions = readSession(sessionPath, System.currentTimeMillis(), gamePid);
            if (permissions != previousPermissions || nowMs >= nextReadMs) {
                nextReadMs = nowMs + 100;
                try {
                    if (permissions == 0 || !Files.isRegularFile(path) || Files.size(path) > MAX_BYTES) {
                        previous = null;
                        current = disabled();
                    } else {
                        String text = new String(Files.readAllBytes(path), StandardCharsets.UTF_8);
                        if (permissions != previousPermissions || !text.equals(previous)) {
                            current = parse(text, permissions);
                            previous = text;
                        }
                    }
                } catch (IOException | RuntimeException invalid) {
                    previous = null;
                    current = disabled();
                }
                previousPermissions = permissions;
            }
            return current;
        }

        private static long readSession(Path path, long nowMs, long gamePid) {
            try {
                if (!Files.isRegularFile(path) || Files.size(path) > MAX_LEASE_BYTES) return 0;
                return permissions(new String(Files.readAllBytes(path), StandardCharsets.UTF_8), nowMs, gamePid);
            } catch (IOException | RuntimeException invalid) {
                return 0;
            }
        }

        static long permissions(String text, long nowMs, long gamePid) {
            Matcher fields = SESSION.matcher(text);
            if (gamePid <= 0 || !fields.matches()) return 0;
            try {
                long owner = Long.parseLong(fields.group(1));
                long game = Long.parseLong(fields.group(2));
                long modules = fields.group(7) == null ? 0 : Long.parseLong(fields.group(7));
                if (modules > 0xffff_ffffL) return 0;
                long updated = Long.parseLong(fields.group(8));
                if (owner <= 0 || owner > 0xffff_ffffL || game != gamePid
                        || updated > nowMs || nowMs - updated > MAX_LEASE_AGE_MS) return 0;
                return ("1".equals(fields.group(3)) ? 1 : 0)
                        | ("1".equals(fields.group(4)) ? 2 : 0)
                        | ("1".equals(fields.group(5)) ? 4 : 0)
                        | ("1".equals(fields.group(6)) ? 8 : 0) | (modules << 4);
            } catch (NumberFormatException invalid) {
                return 0;
            }
        }
    }
}
