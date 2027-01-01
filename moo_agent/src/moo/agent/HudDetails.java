package moo.agent;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.Type;
import java.util.Collection;

/** Optional data supplied by the local renderer, after the geometry and visibility checks. */
final class HudDetails {
    final Method health, maxHealth, display, text, equipment, equipmentName, effects;
    final Method particles, effectName, team;

    HudDetails(Class<?> player, Class<?> entity) {
        health = find(player, "getHealth", "bn");
        Class<?> living = health == null ? player : health.getDeclaringClass();
        maxHealth = find(living, "getMaxHealth", "bu");
        display = find(entity, "getDisplayName", "f_");
        text = display == null ? null : find(display.getReturnType(), "getUnformattedText", "c");
        equipment = find(living, "getEquipmentInSlot", "p", int.class);
        equipmentName = equipment == null ? null : find(equipment.getReturnType(), "getUnlocalizedName", "a");
        effects = find(living, "getActivePotionEffects", "bl");
        Class<?> effect = element(effects);
        particles = find(effect, "getIsShowParticles", "f");
        effectName = find(effect, "getEffectName", "g");
        team = find(living, "getTeam", "bO");
    }

    String living(Object local, Object visible) {
        String hp = points(read(health, visible));
        String max = points(read(maxHealth, visible));
        String shown = ascii(read(text, read(display, visible)), 32);
        StringBuilder gear = new StringBuilder();
        if (equipmentName != null) {
            // Only the rendered hand and four armor slots. No inventory or item tags.
            for (int slot = 0; slot <= 4; slot++) {
                Object name = read(equipmentName, read(equipment, visible, slot));
                if (name instanceof String) append(gear, ascii(strip((String) name), 16));
            }
        }
        StringBuilder visibleEffects = new StringBuilder();
        String strength = "";
        Object active = read(effects, visible);
        if (active instanceof Collection && particles != null && effectName != null) {
            int count = 0;
            for (Object effect : (Collection<?>) active) {
                if (++count > 32) break;
                if (!Boolean.TRUE.equals(read(particles, effect))) continue;
                Object key = read(effectName, effect);
                if (!(key instanceof String)) continue;
                String name = strip((String) key);
                if (name.equals("damageBoost") || name.equals("strength")) {
                    strength = "1";
                    name = "Strength";
                }
                String label = ascii(name, 16);
                if (visibleEffects.length() + label.length() < 64) append(visibleEffects, label);
            }
            if (strength.isEmpty() && visibleEffects.length() != 0) strength = "0";
        }
        Object own = read(team, local), other = read(team, visible);
        String same = own == null || other == null ? "" : own.equals(other) ? "1" : "0";
        if (hp.isEmpty() && max.isEmpty() && shown.isEmpty() && gear.length() == 0
                && visibleEffects.length() == 0 && same.isEmpty()) return "";
        return hp + "|" + max + "|" + shown + "|" + gear + "|" + visibleEffects + "|" + same + "|" + strength;
    }

    private static String points(Object value) {
        if (!(value instanceof Number)) return "";
        float hp = ((Number) value).floatValue();
        return hp >= 0 && Float.isFinite(hp) ? Integer.toString(Math.round(hp)) : "";
    }

    private static String strip(String value) {
        int dot = value.lastIndexOf('.');
        return dot < 0 ? value : value.substring(dot + 1);
    }

    private static String ascii(Object value, int limit) {
        if (!(value instanceof String)) return "";
        String raw = (String) value;
        StringBuilder result = new StringBuilder();
        for (int i = 0; i < raw.length() && result.length() < limit; i++) {
            char ch = raw.charAt(i);
            if (ch == '\u00a7') i++;
            else if (ch >= 32 && ch <= 126 && ch != '|' && ch != ',') result.append(ch);
        }
        return result.toString().trim();
    }

    private static void append(StringBuilder list, String text) {
        if (text.isEmpty()) return;
        if (list.length() != 0) list.append('+');
        list.append(text);
    }

    static final class Dropped {
        final Method stack, item, id;
        final Field count;

        Dropped(Class<?> type) {
            stack = find(type, "getEntityItem", "l");
            Class<?> stackType = stack == null ? null : stack.getReturnType();
            item = find(stackType, "getItem", "b");
            id = item == null ? null : find(item.getReturnType(), "getIdFromItem", "b", item.getReturnType());
            count = optionalField(stackType, int.class, "stackSize", "b");
        }

        String details(Object entity) {
            Object current = read(stack, entity);
            if (current == null || count == null || id == null) return "";
            try {
                Object held = read(item, current);
                if (held == null) return "";
                int number = (Integer) id.invoke(null, held);
                int size = count.getInt(current);
                return number > 0 && size > 0 ? number + "|" + size : "";
            } catch (ReflectiveOperationException | RuntimeException | LinkageError ignored) {
                return "";
            }
        }
    }

    private static final ClassValue<Dropped> DROPS = new ClassValue<Dropped>() {
        @Override protected Dropped computeValue(Class<?> type) { return new Dropped(type); }
    };

    static String drop(Object entity) {
        return DROPS.get(entity.getClass()).details(entity);
    }

    static boolean open(Object tile, String type) {
        if (tile == null) return false;
        boolean ender = type.equals("ender");
        if (!ender && !type.equals("chest") && !type.equals("trapped")) return false;
        Field lid = optionalField(tile.getClass(), float.class, "lidAngle", ender ? "a" : "j");
        try {
            return lid != null && lid.getFloat(tile) > 0f;
        } catch (IllegalAccessException | RuntimeException | LinkageError unavailable) {
            return false;
        }
    }

    private static Method find(Class<?> owner, String mcp, String obf, Class<?>... args) {
        if (owner == null) return null;
        try {
            return VisibleHud.method(owner, mcp, obf, args);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            return null;
        }
    }

    private static Field optionalField(Class<?> owner, Class<?> expected, String mcp, String obf) {
        if (owner == null) return null;
        try {
            return VisibleHud.field(owner, expected, mcp, obf);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            return null;
        }
    }

    private static Class<?> element(Method method) {
        if (method == null) return null;
        try {
            Type generic = method.getGenericReturnType();
            if (!(generic instanceof ParameterizedType)) return null;
            Type[] args = ((ParameterizedType) generic).getActualTypeArguments();
            return args.length == 1 && args[0] instanceof Class<?> ? (Class<?>) args[0] : null;
        } catch (RuntimeException | LinkageError unavailable) {
            return null;
        }
    }

    private static Object read(Method method, Object owner, Object... params) {
        if (owner == null || method == null) return null;
        try {
            return method.invoke(owner, params);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            return null;
        }
    }
}
