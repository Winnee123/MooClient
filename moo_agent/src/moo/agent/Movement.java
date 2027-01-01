package moo.agent;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

/** Optional 1.8.9 movement controls. All reads and writes happen on the game thread. */
final class Movement {
    private final Common common;
    private Sprint run;
    private Jump jump;
    private Object runningPlayer, runningSettings;

    Movement(Class<?> playerClass, Class<?> settingsClass) {
        Common shared = null;
        try {
            shared = new Common(playerClass);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            // A layout mismatch must not prevent the rest of the bridge from starting.
        }
        common = shared;
        if (common == null) return;
        try {
            run = new Sprint(playerClass, settingsClass, common);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            // Sprint and jump delay have independent optional bindings.
        }
        try {
            jump = new Jump(playerClass, settingsClass);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            // Keep Sprint available even if this build has a different cooldown field.
        }
    }

    boolean supportsSprint() { return run != null; }
    boolean supportsNoJumpDelay() { return jump != null; }

    void tick(Object player, Object settings, boolean sprint, boolean noJumpDelay) {
        if (!sprint || player != runningPlayer || settings != runningSettings) release();
        if (player == null || settings == null || !(sprint && run != null || noJumpDelay && jump != null)) {
            return;
        }
        try {
            if (!common.onFoot(player)) {
                release();
                return;
            }
        } catch (ReflectiveOperationException | RuntimeException | LinkageError invalid) {
            release();
            run = null;
            jump = null;
            return;
        }
        if (sprint && run != null) {
            try {
                if (run.manual(settings)) {
                    // The user took over. Never cancel their sprint on disable.
                    runningPlayer = runningSettings = null;
                } else if (!run.canStart(player, settings)) {
                    release();
                } else if (!(Boolean) run.isSprinting.invoke(player)) {
                    run.setSprinting.invoke(player, true);
                    runningPlayer = player;
                    runningSettings = settings;
                }
            } catch (ReflectiveOperationException | RuntimeException | LinkageError invalid) {
                release();
                run = null;
            }
        }
        if (noJumpDelay && jump != null) {
            try {
                jump.update(player, settings);
            } catch (ReflectiveOperationException | RuntimeException | LinkageError invalid) {
                jump = null;
            }
        }
    }

    void release() {
        if (runningPlayer == null) return;
        try {
            if (!run.manual(runningSettings) && (Boolean) run.isSprinting.invoke(runningPlayer)) {
                run.setSprinting.invoke(runningPlayer, false);
            }
        } catch (ReflectiveOperationException | RuntimeException | LinkageError invalid) {
            run = null;
        } finally {
            runningPlayer = runningSettings = null;
        }
    }

    private static final class Common {
        final Field riding, capabilities, flying;
        final Method alive, spectator, water, lava;

        Common(Class<?> player) throws ReflectiveOperationException {
            riding = field(player, null, "m", "ridingEntity");
            capabilities = field(player, null, "bA", "capabilities");
            flying = field(capabilities.getType(), boolean.class, "b", "isFlying");
            alive = method(player, boolean.class, "ai", "isEntityAlive");
            spectator = method(player, boolean.class, "v", "isSpectator");
            water = method(player, boolean.class, "V", "isInWater");
            lava = method(player, boolean.class, "ab", "isInLava");
        }

        boolean onFoot(Object player) throws ReflectiveOperationException {
            Object caps = capabilities.get(player);
            return caps != null && !flying.getBoolean(caps) && riding.get(player) == null
                    && (Boolean) alive.invoke(player) && !(Boolean) spectator.invoke(player)
                    && !(Boolean) water.invoke(player) && !(Boolean) lava.invoke(player);
        }
    }

    private static final class Sprint {
        final Common common;
        final Field input, forward, collision, allowFlying, sprintKey, sneakKey, blindness;
        final Method keyDown, isSprinting, setSprinting, using, sneaking, food, level, hasPotion;

        Sprint(Class<?> player, Class<?> settings, Common common) throws ReflectiveOperationException {
            this.common = common;
            input = field(player, null, "b", "movementInput");
            forward = field(input.getType(), float.class, "b", "moveForward");
            collision = field(player, boolean.class, "D", "isCollidedHorizontally");
            allowFlying = field(common.capabilities.getType(), boolean.class, "c", "allowFlying");
            sprintKey = field(settings, null, "ae", "keyBindSprint");
            sneakKey = field(settings, sprintKey.getType(), "ad", "keyBindSneak");
            keyDown = method(sprintKey.getType(), boolean.class, "d", "isKeyDown");
            isSprinting = method(player, boolean.class, "aw", "isSprinting");
            setSprinting = method(player, void.class, "d", "setSprinting", boolean.class);
            using = method(player, boolean.class, "bS", "isUsingItem");
            sneaking = method(player, boolean.class, "av", "isSneaking");
            food = method(player, null, "cl", "getFoodStats");
            level = method(food.getReturnType(), int.class, "a", "getFoodLevel");
            Class<?> potion = Class.forName("cl".equals(food.getName()) ? "pe" : "net.minecraft.potion.Potion",
                    false, player.getClassLoader());
            blindness = field(potion, potion, "q", "blindness");
            hasPotion = method(player, boolean.class, "a", "isPotionActive", potion);
        }

        boolean manual(Object settings) throws ReflectiveOperationException {
            return (Boolean) keyDown.invoke(sprintKey.get(settings));
        }

        boolean canStart(Object player, Object settings) throws ReflectiveOperationException {
            Object movement = input.get(player);
            return movement != null && forward.getFloat(movement) >= 0.8f
                    && !collision.getBoolean(player) && !(Boolean) sneaking.invoke(player)
                    && !(Boolean) keyDown.invoke(sneakKey.get(settings))
                    && !(Boolean) using.invoke(player)
                    && (allowFlying.getBoolean(common.capabilities.get(player))
                        || (Integer) level.invoke(food.invoke(player)) > 6)
                    && !(Boolean) hasPotion.invoke(player, blindness.get(null));
        }
    }

    private static final class Jump {
        final Field ticks, grounded, jumpKey;
        final Method keyDown;

        Jump(Class<?> player, Class<?> settings) throws ReflectiveOperationException {
            ticks = field(player, int.class, "bn", "jumpTicks");
            grounded = field(player, boolean.class, "C", "onGround");
            jumpKey = field(settings, null, "ac", "keyBindJump");
            keyDown = method(jumpKey.getType(), boolean.class, "d", "isKeyDown");
        }

        void update(Object player, Object settings) throws ReflectiveOperationException {
            // Vanilla still decides whether to jump. Do not synthesize key presses or call jump().
            if (grounded.getBoolean(player) && ticks.getInt(player) > 0
                    && (Boolean) keyDown.invoke(jumpKey.get(settings))) {
                ticks.setInt(player, 0);
            }
        }
    }

    private static Field field(Class<?> type, Class<?> expected, String... names) throws NoSuchFieldException {
        for (String name : names) {
            for (Class<?> owner = type; owner != null; owner = owner.getSuperclass()) {
                try {
                    Field f = owner.getDeclaredField(name);
                    if (expected != null && f.getType() != expected) continue;
                    f.setAccessible(true);
                    return f;
                } catch (NoSuchFieldException absent) {
                    // Try the next owner or name.
                }
            }
        }
        throw new NoSuchFieldException(type.getName());
    }

    private static Method method(Class<?> type, Class<?> expected, String obfuscated, String name,
                                 Class<?>... arguments) throws NoSuchMethodException {
        for (String candidate : new String[]{obfuscated, name}) {
            for (Class<?> owner = type; owner != null; owner = owner.getSuperclass()) {
                try {
                    Method m = owner.getDeclaredMethod(candidate, arguments);
                    if (expected != null && m.getReturnType() != expected) continue;
                    m.setAccessible(true);
                    return m;
                } catch (NoSuchMethodException absent) {
                    // Try the next owner or name.
                }
            }
        }
        throw new NoSuchMethodException(type.getName());
    }
}
