package moo.agent;

import java.util.Collections;
import java.util.HashMap;
import java.util.Map;

/** Read-only preferences. Session and world checks still own every activation. */
final class ModuleOptions {
    private final Map<String, Integer> values;
    private static final ModuleOptions DEFAULTS = parse(Collections.<String, String>emptyMap());

    private ModuleOptions(Map<String, Integer> values) {
        this.values = values;
    }

    static ModuleOptions defaults() { return DEFAULTS; }

    static ModuleOptions parse(Map<String, String> source) {
        Map<String, Integer> result = new HashMap<>();
        read(source, result, "sprint_min_food", 7, 20, 7);
        read(source, result, "no_jump_delay_delay", 0, 9, 0);
        read(source, result, "inv_walk_forward_back", 0, 1, 1);
        read(source, result, "inv_walk_strafe", 0, 1, 1);
        read(source, result, "null_move_forward_back", 0, 1, 1);
        read(source, result, "null_move_strafe", 0, 1, 1);
        read(source, result, "safe_walk_forward", 0, 1, 1);
        read(source, result, "safe_walk_backward", 0, 1, 1);
        read(source, result, "safe_walk_strafe", 0, 1, 1);
        read(source, result, "bridge_assist_diagonal", 0, 1, 1);
        read(source, result, "auto_tool_min_durability", 2, 100, 2);
        read(source, result, "auto_tool_restore", 0, 1, 1);
        read(source, result, "auto_weapon_min_durability", 2, 100, 2);
        read(source, result, "auto_weapon_restore", 0, 1, 1);
        read(source, result, "refill_threshold", 1, 100, 100);
        read(source, result, "inv_manager_rows", 1, 3, 3);
        read(source, result, "chest_stealer_delay_ms", 250, 1500, 250);
        read(source, result, "auto_soup_selected_only", 0, 1, 0);
        read(source, result, "auto_pot_health", 1, 50, 50);
        read(source, result, "teams_require_team", 0, 1, 0);
        read(source, result, "anti_bot_min_ticks", 20, 200, 20);
        read(source, result, "friends_lock", 0, 1, 0);
        read(source, result, "friends_notify", 0, 1, 1);
        read(source, result, "weapons_sword", 0, 1, 1);
        read(source, result, "weapons_axe", 0, 1, 1);
        return new ModuleOptions(result);
    }

    private static void read(Map<String, String> source, Map<String, Integer> result,
                             String key, int low, int high, int fallback) {
        String raw = source.get("visual_" + key);
        int value = fallback;
        if (raw != null) {
            try {
                value = Math.max(low, Math.min(high, Integer.parseInt(raw)));
            } catch (NumberFormatException ignored) {
                // Malformed values fall back independently of the rest of the module.
            }
        }
        result.put(key, value);
    }

    int get(String module, String option) {
        String key = module + "_" + option;
        Integer value = values.get(key);
        if (value == null) throw new IllegalArgumentException("Unknown module preference " + key);
        return value;
    }

    boolean on(String module, String option) {
        return get(module, option) != 0;
    }
}
