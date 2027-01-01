package moo.agent;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;

/** Temporary client-side video settings. All access belongs on the game thread. */
final class VisualSettings {
    static final int FULLBRIGHT = 1;
    static final int NO_HURT_CAM = 2;
    static final int ANTI_DEBUFF = 64;

    private Field gamma;
    private Nausea nausea;
    private Object owner;
    private float previous, applied;
    private float fadeFrom, fadeTo;
    private long fadeStart;
    private int fadeLength;

    VisualSettings(Class<?> minecraft, Class<?> player, Class<?> settings) {
        gamma = setting(settings, float.class, "gammaSetting", "aJ");
        try {
            nausea = new Nausea(player);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unsupported) {
            // A missing visual effect mapping does not disable brightness.
        }
    }

    int supported() {
        // Vanilla 1.8.9 derives its tilt from the player's damage state.
        // There is no separate camera control to advertise on this version.
        return (gamma == null ? 0 : FULLBRIGHT) | (nausea == null ? 0 : ANTI_DEBUFF);
    }

    void tick(Object minecraft, Object player, Object settings, int enabled) {
        tick(minecraft, player, settings, enabled, 1000, 100);
    }

    void tick(Object minecraft, Object player, Object settings, int enabled, int brightness, int reduction) {
        tick(minecraft, player, settings, enabled, brightness, reduction, 0);
    }

    void tick(Object minecraft, Object player, Object settings, int enabled, int brightness, int reduction, int fadeMs) {
        update(minecraft, player, settings, enabled, brightness, reduction, fadeMs, System.nanoTime());
    }

    void update(Object minecraft, Object player, Object settings, int enabled, int brightness, int reduction,
                int fadeMs, long now) {
        if (nausea != null) {
            try {
                if (minecraft == null || player == null || (enabled & ANTI_DEBUFF) == 0) nausea.restore();
                else nausea.reduce(player, (100 - Math.max(10, Math.min(100, reduction))) / 100f);
            } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
                nausea.restore();
                nausea = null;
            }
        }
        if (owner != settings) restoreGamma();
        if (gamma == null) return;
        boolean on = (enabled & FULLBRIGHT) != 0;
        fadeMs = Math.max(0, Math.min(2000, fadeMs));
        if ((!on && (owner == null || fadeMs == 0)) || minecraft == null || player == null
                || !gamma.getDeclaringClass().isInstance(settings)) {
            restoreGamma();
            return;
        }
        try {
            float desired = Math.max(100, Math.min(1000, brightness)) / 100f;
            float current = gamma.getFloat(settings);
            if (owner == null || current != applied) {
                // Remember slider changes independently of our own updates.
                owner = null;
                if (!on || !Float.isFinite(current) || current >= desired) return;
                previous = current;
            }
            desired = on ? Math.max(previous, desired) : previous;
            if (owner == null || desired != fadeTo || fadeMs != fadeLength) {
                fadeFrom = current;
                fadeTo = desired;
                fadeStart = now;
                fadeLength = fadeMs;
            }
            long duration = fadeLength * 1000000L;
            long elapsed = Math.max(0L, now - fadeStart);
            if (elapsed < duration) {
                float t = elapsed / (float) duration;
                desired = fadeFrom + (fadeTo - fadeFrom) * t * t * (3f - 2f * t);
            } else if (!on) {
                restoreGamma();
                return;
            }
            if (current != desired) gamma.setFloat(settings, desired);
            applied = desired;
            owner = settings;
        } catch (IllegalAccessException | RuntimeException | LinkageError unavailable) {
            restoreGamma();
            gamma = null;
        }
    }

    void release() {
        restoreGamma();
        if (nausea != null) nausea.restore();
    }

    private void restoreGamma() {
        if (owner == null) return;
        try {
            if (gamma.getFloat(owner) == applied) {
                gamma.setFloat(owner, previous);
            }
        } catch (IllegalAccessException | RuntimeException | LinkageError unavailable) {
            gamma = null;
        } finally {
            owner = null;
        }
    }

    private static Field setting(Class<?> settings, Class<?> expected, String... names) {
        for (String name : names) {
            for (Class<?> type = settings; type != null; type = type.getSuperclass()) {
                try {
                    Field field = type.getDeclaredField(name);
                    int modifiers = field.getModifiers();
                    if (field.getType() != expected || Modifier.isStatic(modifiers)
                            || Modifier.isFinal(modifiers)) continue;
                    field.setAccessible(true);
                    return field;
                } catch (NoSuchFieldException missing) {
                    // Continue through the hierarchy for wrapped game settings.
                } catch (RuntimeException | LinkageError unavailable) {
                    return null;
                }
            }
        }
        return null;
    }

    /** Only the two client-side interpolation samples used for screen distortion. */
    private static final class Nausea {
        private final Field intensity, previous, inPortal, confusion;
        private final Method active;
        private Object owner;
        private float originalNow, originalLast, appliedNow, appliedLast;

        Nausea(Class<?> player) throws ReflectiveOperationException {
            intensity = setting(player, float.class, "timeInPortal", "bH");
            previous = setting(player, float.class, "prevTimeInPortal", "bI");
            inPortal = setting(player, boolean.class, "inPortal", "ak");
            if (intensity == null || previous == null || inPortal == null) {
                throw new NoSuchFieldException("No distortion samples");
            }
            boolean obfuscated = "bH".equals(intensity.getName());
            active = activeMethod(player, obfuscated);
            Class<?> potion = active.getParameterTypes()[0];
            confusion = potion.getDeclaredField(obfuscated ? "k" : "confusion");
            if (confusion.getType() != potion || !Modifier.isStatic(confusion.getModifiers())) {
                throw new NoSuchFieldException("Unexpected potion layout");
            }
            confusion.setAccessible(true);
            active.setAccessible(true);
        }

        private static Method activeMethod(Class<?> player, boolean obfuscated) throws NoSuchMethodException {
            String method = obfuscated ? "a" : "isPotionActive";
            String potion = obfuscated ? "pe" : "Potion";
            for (Method candidate : player.getMethods()) {
                if (candidate.getName().equals(method) && candidate.getParameterCount() == 1
                        && candidate.getReturnType() == boolean.class && !Modifier.isStatic(candidate.getModifiers())
                        && candidate.getParameterTypes()[0].getSimpleName().equals(potion)) return candidate;
            }
            throw new NoSuchMethodException("No potion check");
        }

        void reduce(Object player, float scale) throws ReflectiveOperationException {
            if (owner != player) restore();
            if (inPortal.getBoolean(player) || !(Boolean) active.invoke(player, confusion.get(null))) {
                restore();
                return;
            }
            float now = intensity.getFloat(player);
            float last = previous.getFloat(player);
            if (owner == null || now != appliedNow || last != appliedLast) {
                // Only the vanilla nausea increment is eligible. A portal drives
                // these same samples with a larger step.
                if (!(now > 0 && now <= 1 && last >= 0 && last <= now)
                        || Math.abs(now - Math.min(1f, last + 1f / 150f)) > 0.00001f) {
                    owner = null;
                    return;
                }
                // Minecraft advanced from our reduced sample. Reconstruct the
                // original ramp before scaling, including a skipped game tick.
                float offset = owner != null && last >= appliedNow && last - appliedNow < 0.05f
                        ? originalNow - appliedNow : 0;
                originalNow = Math.min(1, now + offset);
                originalLast = Math.min(1, last + offset);
            }
            appliedNow = originalNow * scale;
            appliedLast = originalLast * scale;
            owner = player;
            previous.setFloat(player, appliedLast);
            intensity.setFloat(player, appliedNow);
        }

        void restore() {
            if (owner == null) return;
            try {
                if (intensity.getFloat(owner) == appliedNow && previous.getFloat(owner) == appliedLast) {
                    previous.setFloat(owner, originalLast);
                    intensity.setFloat(owner, originalNow);
                }
            } catch (IllegalAccessException | RuntimeException | LinkageError unavailable) {
                // Discard a stale world reference.
            } finally {
                owner = null;
            }
        }
    }
}
