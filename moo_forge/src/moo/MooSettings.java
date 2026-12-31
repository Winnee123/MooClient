package moo;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Arrays;

/** Immutable settings read from the same JSON file as the MooClient HUD. */
final class MooSettings {
    final boolean aimEnabled;
    final boolean jumpEnabled;
    final int aimMode;
    final int[] aim; // fov, range, yaw, pitch, reaction, variation
    final int jumpDelayMs;
    final int jumpMaxWaitMs;

    private MooSettings(boolean aimEnabled, boolean jumpEnabled, int aimMode,
                        int[] aim, int jumpDelayMs, int jumpMaxWaitMs) {
        this.aimEnabled = aimEnabled;
        this.jumpEnabled = jumpEnabled;
        this.aimMode = aimMode;
        this.aim = aim;
        this.jumpDelayMs = jumpDelayMs;
        this.jumpMaxWaitMs = jumpMaxWaitMs;
    }

    static MooSettings disabled() {
        return new MooSettings(false, false, 0, new int[]{35, 45, 30, 20, 0, 0}, 0, 180);
    }

    static MooSettings parse(String text) {
        JsonElement root = new JsonParser().parse(text);
        if (!root.isJsonObject()) throw new IllegalArgumentException("Config must be a JSON object");
        JsonObject json = root.getAsJsonObject();
        String modeName = string(json, "aim_modo", "normal");
        // Silent needs a packet hook. Older configs select Normal until one exists.
        int mode = "human".equals(modeName) ? 2 : 0;
        String prefix = mode == 2 ? "aim_human_" : "aim_normal_";
        int[] defaults = mode == 2
                ? new int[]{24, 40, 25, 18, 110, 18}
                : new int[]{35, 45, 30, 20, 0, 0};
        int[] values = new int[]{
                number(json, prefix + "fov", defaults[0], 5, 90),
                number(json, prefix + "alcance", defaults[1], 10, 60),
                number(json, prefix + "yaw", defaults[2], 1, 100),
                number(json, prefix + "pitch", defaults[3], 1, 100),
                number(json, prefix + "reaccion", defaults[4], 0, 300),
                number(json, prefix + "variacion", defaults[5], 0, 50)
        };
        int maxWait = number(json, "jump_reset_max_wait_ms", 180, 0, 2000);
        int delay = Math.min(number(json, "jump_reset_delay_ms", 0, 0, 2000), maxWait);
        return new MooSettings(
                bool(json, "mod_aim_assist", false),
                bool(json, "mod_jump_reset", false),
                mode, values, delay, maxWait);
    }

    boolean sameAimConfiguration(MooSettings other) {
        return other != null && aimMode == other.aimMode && Arrays.equals(aim, other.aim);
    }

    private static boolean bool(JsonObject json, String key, boolean fallback) {
        try {
            JsonElement value = json.get(key);
            return value == null || value.isJsonNull() ? fallback : value.getAsBoolean();
        } catch (RuntimeException invalid) {
            return fallback;
        }
    }

    private static String string(JsonObject json, String key, String fallback) {
        try {
            JsonElement value = json.get(key);
            return value == null || value.isJsonNull() ? fallback : value.getAsString();
        } catch (RuntimeException invalid) {
            return fallback;
        }
    }

    private static int number(JsonObject json, String key, int fallback, int minimum, int maximum) {
        int value;
        try {
            JsonElement element = json.get(key);
            value = element == null || element.isJsonNull() ? fallback : element.getAsInt();
        } catch (RuntimeException invalid) {
            value = fallback;
        }
        return Math.max(minimum, Math.min(maximum, value));
    }

    /** Reads at most ten times a second and fails closed on a missing or invalid file. */
    static final class Watcher {
        private static final int MAX_CONFIG_BYTES = 128 * 1024;
        private final Path path;
        private long nextReadMs;
        private String previous;
        private MooSettings current = disabled();

        Watcher(Path path) { this.path = path; }

        static Watcher local() {
            String appData = System.getenv("APPDATA");
            Path root = appData == null || appData.isEmpty()
                    ? Paths.get(System.getProperty("user.home")) : Paths.get(appData);
            return new Watcher(root.resolve("MooClient").resolve("config.json"));
        }

        MooSettings refresh(long nowMs) {
            if (nowMs < nextReadMs) return current;
            nextReadMs = nowMs + 100;
            try {
                if (!Files.isRegularFile(path) || Files.size(path) > MAX_CONFIG_BYTES) {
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
