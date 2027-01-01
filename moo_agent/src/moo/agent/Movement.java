package moo.agent;

import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

/** Optional 1.8.9 movement controls. All reads and writes happen on the game thread. */
final class Movement {
    private final Common common;
    private Sprint run;
    private Field jumpTicks;
    private ModuleOptions preferences = ModuleOptions.defaults();
    // One attempt per uninterrupted forward movement. Minecraft can end
    // sprinting (e.g. on a hit) without this controller fighting it next tick.
    private Object attemptedPlayer, attemptedSettings;
    private boolean ownsSprint;

    Movement(Class<?> playerClass, Class<?> settingsClass) {
        Common shared = null;
        try {
            shared = new Common(playerClass, settingsClass);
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
            jumpTicks = field(playerClass, int.class, "bn", "jumpTicks");
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            // Keep Sprint available even if this build has a different cooldown field.
        }
    }

    boolean supportsSprint() { return run != null; }
    boolean supportsNoJumpDelay() { return jumpTicks != null; }

    void configure(ModuleOptions opts) {
        preferences = opts == null ? ModuleOptions.defaults() : opts;
    }

    boolean jumping(Object settings) {
        if (settings == null || common == null) return false;
        try {
            return common.jumping(settings);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            return false;
        }
    }

    void tick(Object player, Object settings, boolean sprint, boolean noJumpDelay) {
        if (!sprint || player != attemptedPlayer || settings != attemptedSettings) release();
        if (player == null || settings == null || !(sprint && run != null || noJumpDelay && jumpTicks != null)) {
            return;
        }
        try {
            if (!common.onFoot(player) || common.jumpKey.get(settings) == null) {
                release();
                return;
            }
        } catch (InvocationTargetException transientState) {
            release();
            return;
        } catch (ReflectiveOperationException | RuntimeException | LinkageError invalid) {
            release();
            run = null;
            jumpTicks = null;
            return;
        }
        if (sprint && run != null) {
            try {
                boolean manual = run.manual(settings);
                if (!run.canContinue(player, settings, preferences.get("sprint", "min_food"))) {
                    release();
                } else if (manual || (Boolean) run.isSprinting.invoke(player)) {
                    // A manual or pre-existing sprint belongs to the player.
                    if (attemptedPlayer == null || manual) ownsSprint = false;
                    attemptedPlayer = player;
                    attemptedSettings = settings;
                } else if (attemptedPlayer != null) {
                    // The game cancelled this sprint. Respect that cancellation
                    // and relinquish ownership even if it starts again later.
                    ownsSprint = false;
                } else if (run.canStart(player, settings)) {
                    run.setSprinting.invoke(player, true);
                    attemptedPlayer = player;
                    attemptedSettings = settings;
                    ownsSprint = true;
                }
            } catch (InvocationTargetException transientState) {
                release();
            } catch (ReflectiveOperationException | RuntimeException | LinkageError invalid) {
                release();
                run = null;
            }
        }
        if (noJumpDelay && jumpTicks != null) {
            try {
                // Vanilla still decides whether to jump. Never generate another jump.
                int delay = preferences.get("no_jump_delay", "delay");
                int remaining = jumpTicks.getInt(player);
                if (common.grounded.getBoolean(player) && remaining > delay && remaining <= 10
                        && common.jumping(settings)) {
                    jumpTicks.setInt(player, delay);
                }
            } catch (InvocationTargetException transientInput) {
                // No current key state. Keep the game's existing cooldown.
            } catch (ReflectiveOperationException | RuntimeException | LinkageError invalid) {
                jumpTicks = null;
            }
        }
    }

    void release() {
        if (attemptedPlayer == null) return;
        try {
            if (ownsSprint && !run.manual(attemptedSettings) && (Boolean) run.isSprinting.invoke(attemptedPlayer)) {
                run.setSprinting.invoke(attemptedPlayer, false);
            }
        } catch (InvocationTargetException transientState) {
            // Do not override a sprint if its owner can no longer be verified.
        } catch (ReflectiveOperationException | RuntimeException | LinkageError invalid) {
            run = null;
        } finally {
            attemptedPlayer = attemptedSettings = null;
            ownsSprint = false;
        }
    }

    private static final class Common {
        final Field riding, capabilities, flying, grounded, jumpKey;
        final Method alive, spectator, water, lava, keyDown;

        Common(Class<?> player, Class<?> settings) throws ReflectiveOperationException {
            riding = field(player, null, "m", "ridingEntity");
            capabilities = field(player, null, "bA", "capabilities");
            flying = field(capabilities.getType(), boolean.class, "b", "isFlying");
            grounded = field(player, boolean.class, "C", "onGround");
            jumpKey = field(settings, null, "ac", "keyBindJump");
            keyDown = method(jumpKey.getType(), boolean.class, "d", "isKeyDown");
            alive = method(player, boolean.class, "ai", "isEntityAlive");
            spectator = method(player, boolean.class, "v", "isSpectator");
            water = method(player, boolean.class, "V", "isInWater");
            lava = method(player, boolean.class, "ab", "isInLava");
        }

        boolean jumping(Object settings) throws ReflectiveOperationException {
            return (Boolean) keyDown.invoke(jumpKey.get(settings));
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
        final Field input, forward, collision, allowFlying, sprintKey, sneakKey, blindness, hurtTime;
        final Method isSprinting, setSprinting, using, sneaking, food, level, hasPotion;

        Sprint(Class<?> player, Class<?> settings, Common common) throws ReflectiveOperationException {
            this.common = common;
            input = field(player, null, "b", "movementInput");
            forward = field(input.getType(), float.class, "b", "moveForward");
            collision = field(player, boolean.class, "D", "isCollidedHorizontally");
            hurtTime = field(player, int.class, "au", "hurtTime");
            allowFlying = field(common.capabilities.getType(), boolean.class, "c", "allowFlying");
            sprintKey = field(settings, common.jumpKey.getType(), "ae", "keyBindSprint");
            sneakKey = field(settings, sprintKey.getType(), "ad", "keyBindSneak");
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
            Object key = sprintKey.get(settings);
            return key != null && (Boolean) common.keyDown.invoke(key);
        }

        boolean canStart(Object player, Object settings) throws ReflectiveOperationException {
            return common.grounded.getBoolean(player) && hurtTime.getInt(player) == 0
                    && !common.jumping(settings);
        }

        boolean canContinue(Object player, Object settings, int minFood) throws ReflectiveOperationException {
            Object movement = input.get(player);
            Object sneak = sneakKey.get(settings);
            if (sneak == null || sprintKey.get(settings) == null) return false;
            return movement != null && forward.getFloat(movement) >= 0.8f
                    && !collision.getBoolean(player) && !(Boolean) sneaking.invoke(player)
                    && !(Boolean) common.keyDown.invoke(sneak)
                    && !(Boolean) using.invoke(player)
                    && (allowFlying.getBoolean(common.capabilities.get(player)) || fed(player, minFood))
                    && !(Boolean) hasPotion.invoke(player, blindness.get(null));
        }

        private boolean fed(Object player, int minFood) throws ReflectiveOperationException {
            Object hunger = food.invoke(player);
            return hunger != null && (Integer) level.invoke(hunger) >= minFood;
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
