package moo.agent;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;

/** Temporary client-side video settings. All access belongs on the game thread. */
final class VisualSettings {
    static final int FULLBRIGHT = 1;
    static final int NO_HURT_CAM = 2;
    static final int ANTI_DEBUFF = 64;
    private static final float BRIGHT_GAMMA = 10.0f;

    private Field gamma;
    private Nausea nausea;
    private Object owner;
    private float previous;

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
        if (minecraft != null && player != null && nausea != null && (enabled & ANTI_DEBUFF) != 0) {
            try {
                nausea.reduce(player);
            } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
                nausea = null;
            }
        }
        if (owner != settings) release();
        if (gamma == null) return;
        if ((enabled & FULLBRIGHT) == 0 || minecraft == null || player == null
                || !gamma.getDeclaringClass().isInstance(settings)) {
            release();
            return;
        }
        try {
            float current = gamma.getFloat(settings);
            if (current == BRIGHT_GAMMA) return;
            // The slider or another controller may have changed the value.
            // Remember the latest preference, including custom gamma ranges.
            owner = null;
            if (!Float.isFinite(current) || current > BRIGHT_GAMMA) return;
            previous = current;
            gamma.setFloat(settings, BRIGHT_GAMMA);
            owner = settings;
        } catch (IllegalAccessException | RuntimeException | LinkageError unavailable) {
            release();
            gamma = null;
        }
    }

    void release() {
        if (owner == null) return;
        try {
            if (gamma.getFloat(owner) == BRIGHT_GAMMA) {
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

        void reduce(Object player) throws ReflectiveOperationException {
            if (inPortal.getBoolean(player)) return;
            float now = intensity.getFloat(player);
            float last = previous.getFloat(player);
            if (!(now > 0 && now <= 1 && last >= 0 && last <= now)) return;
            // Vanilla also drives these samples when the player enters a portal.
            // Skip its larger step even when it has already reset the inPortal flag.
            if (Math.abs(now - Math.min(1f, last + 1f / 150f)) > 0.00001f) return;
            if (!(Boolean) active.invoke(player, confusion.get(null))) return;
            // Leave the potion and its duration alone. Vanilla resumes its own
            // transition on the next tick when the module is disabled.
            previous.setFloat(player, 0f);
            intensity.setFloat(player, 0f);
        }
    }
}
