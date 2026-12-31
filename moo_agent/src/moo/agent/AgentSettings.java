package moo.agent;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Arrays;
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
    final int aimMode;
    final int[] aim; // fov, range in tenths, yaw, pitch, reaction, variation
    final int jumpDelayMs;
    final int jumpMaxWaitMs;

    private AgentSettings(boolean aimEnabled, boolean jumpEnabled, int aimMode,
                          int[] aim, int jumpDelayMs, int jumpMaxWaitMs) {
        this.aimEnabled = aimEnabled;
        this.jumpEnabled = jumpEnabled;
        this.aimMode = aimMode;
        this.aim = aim;
        this.jumpDelayMs = jumpDelayMs;
        this.jumpMaxWaitMs = jumpMaxWaitMs;
    }

    static AgentSettings disabled() {
        return new AgentSettings(false, false, 0, new int[]{35, 45, 30, 20, 0, 0}, 0, 180);
    }

    static AgentSettings parse(String text) {
        String trimmed = text.trim();
        if (!trimmed.startsWith("{") || !trimmed.endsWith("}")) {
            throw new IllegalArgumentException("Expected a configuration object");
        }
        Map<String, String> values = new HashMap<>();
        Matcher matcher = ENTRY.matcher(trimmed);
        while (matcher.find()) values.put(matcher.group(1), matcher.group(2));

        boolean human = "\"human\"".equals(values.get("aim_modo"));
        boolean silent = "\"silent\"".equals(values.get("aim_modo"));
        // Silent needs a separate packet adapter. Do not silently move the camera.
        int mode = human ? 2 : 0;
        String prefix = human ? "aim_human_" : "aim_normal_";
        int[] defaults = human
                ? new int[]{24, 40, 25, 18, 110, 18}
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
        return new AgentSettings(
                bool(values, "mod_aim_assist", false) && !silent,
                bool(values, "mod_jump_reset", false),
                mode, settings, delay, maxWait);
    }

    boolean sameAimConfiguration(AgentSettings other) {
        return other != null && aimMode == other.aimMode && Arrays.equals(aim, other.aim);
    }

    private static boolean bool(Map<String, String> values, String key, boolean fallback) {
        String value = values.get(key);
        if ("true".equals(value)) return true;
        if ("false".equals(value)) return false;
        return fallback;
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
        private final Path path;
        private long nextReadMs;
        private String previous;
        private AgentSettings current = disabled();

        private Watcher(Path path) {
            this.path = path;
        }

        static Watcher local() {
            String override = System.getProperty("mooclient.config");
            if (override != null && !override.trim().isEmpty()) {
                return new Watcher(Paths.get(override).toAbsolutePath());
            }
            String appData = System.getenv("APPDATA");
            Path root = appData == null || appData.isEmpty()
                    ? Paths.get(System.getProperty("user.home")) : Paths.get(appData);
            return new Watcher(root.resolve("MooClient").resolve("config.json"));
        }

        AgentSettings refresh(long nowMs) {
            if (nowMs < nextReadMs) return current;
            nextReadMs = nowMs + 100;
            try {
                if (!Files.isRegularFile(path) || Files.size(path) > MAX_BYTES) {
                    previous = null;
                    current = disabled();
                    return current;
                }
                String text = new String(Files.readAllBytes(path), StandardCharsets.UTF_8);
                if (!text.equals(previous)) {
                    current = parse(text);
                    previous = text;
                }
            } catch (IOException | RuntimeException invalid) {
                previous = null;
                current = disabled();
            }
            return current;
        }
    }
}
