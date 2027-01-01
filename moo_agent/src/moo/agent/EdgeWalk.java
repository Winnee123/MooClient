package moo.agent;

import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.List;

/** Grounded ledge controls. Only the local sneak binding can be changed. */
final class EdgeWalk {
    static final int SAFE_WALK = 16;
    static final int BRIDGE_ASSIST = 32;

    private Keys keys;
    private BlockUse blockUse;
    private ModuleOptions preferences = ModuleOptions.defaults();
    private Object ownedKey, owner, ownerWorld;
    private boolean yielded;

    EdgeWalk(Class<?> minecraft, Class<?> player, Class<?> settings) {
        this(minecraft, player, settings, null);
    }

    // The overload lets the isolated test provide its own item class.
    EdgeWalk(Class<?> minecraft, Class<?> player, Class<?> settings, Class<?> blockType) {
        try {
            keys = new Keys(minecraft, player, settings);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            return;
        }
        try {
            blockUse = new BlockUse(player, settings, keys.sneak.getType(), blockType);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            // The basic ledge check does not depend on inventory bindings.
        }
    }

    int supported() {
        return keys == null ? 0 : SAFE_WALK | (blockUse == null ? 0 : BRIDGE_ASSIST);
    }

    void configure(ModuleOptions opts) {
        preferences = opts == null ? ModuleOptions.defaults() : opts;
    }

    void tick(Object minecraft, Object player, Object settings, int enabled) {
        if ((enabled & supported()) == 0 || minecraft == null || player == null || settings == null) {
            release();
            return;
        }
        try {
            Object world = keys.world.get(minecraft);
            Object sneak = keys.sneak.get(settings);
            if (owner != player || world != ownerWorld || ownedKey != sneak) release();
            if (keys == null || world == null || sneak == null || !keys.canWalk(minecraft, player, settings)) {
                release();
                return;
            }
            int forward = keys.axis(settings, keys.forward, keys.back);
            int left = keys.axis(settings, keys.left, keys.right);
            // A diagonal follows the forward/backward setting. Strafe alone
            // controls pure lateral movement. Bridge Assist has its own gate.
            String heading = forward > 0 ? "forward" : forward < 0 ? "backward" : "strafe";
            boolean assist = (enabled & SAFE_WALK) != 0 && preferences.on("safe_walk", heading);
            if (!assist && forward < 0 && blockUse != null && (enabled & BRIDGE_ASSIST) != 0
                    && (left == 0 || preferences.on("bridge_assist", "diagonal"))) {
                try {
                    assist = blockUse.placing(keys, player, settings);
                } catch (InvocationTargetException transientStack) {
                    // A changing held stack can fail for one sample.
                    release();
                    return;
                } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
                    blockUse = null;
                }
            }
            if (!assist || (forward == 0 && left == 0) || !keys.atLedge(player, world, forward, left)) {
                release();
                return;
            }
            // A hold can also predate the approach. Remember that handoff
            // until the player moves away, so letting go stays effective.
            if (keys.physical(sneak) || (ownedKey == null && keys.down(sneak))) {
                ownedKey = sneak;
                owner = player;
                ownerWorld = world;
                yielded = true;
                return;
            }
            // If the player or another control cancelled our hold, wait until
            // this ledge approach ends before taking ownership again.
            if (ownedKey != null) {
                if (!keys.down(sneak)) yielded = true;
                return;
            }
            // Avoid global key-code dispatch. A remapped key may have other actions.
            if (!keys.down(sneak)) {
                keys.pressed.setBoolean(sneak, true);
                ownedKey = sneak;
                owner = player;
                ownerWorld = world;
            }
        } catch (InvocationTargetException transientSample) {
            // Treat a missing collision/input sample as unknown ground.
            release();
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            release();
            keys = null;
        }
    }

    void release() {
        if (ownedKey == null) return;
        if (yielded) {
            forget();
            return;
        }
        boolean manual = false;
        try {
            manual = keys.physical(ownedKey);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            // The input system may already have shut down. Clear our own hold.
        }
        try {
            if (!manual) keys.pressed.setBoolean(ownedKey, false);
        } catch (IllegalAccessException | RuntimeException unavailable) {
            keys = null;
        } finally {
            forget();
        }
    }

    private void forget() {
        ownedKey = owner = ownerWorld = null;
        yielded = false;
    }

    private static final class Keys {
        final Field world, focus, screen, sneak, pressed, forward, back, left, right, jump;
        final Field grounded, riding, capabilities, flying, yaw, x, y, z;
        final Method physical, down, alive, spectator, water, lava, collisions;
        final Constructor<?> box;

        Keys(Class<?> mc, Class<?> player, Class<?> settings) throws ReflectiveOperationException {
            world = field(mc, null, "f", "theWorld");
            focus = field(mc, boolean.class, "r", "inGameHasFocus");
            screen = field(mc, null, "m", "currentScreen");
            sneak = field(settings, null, "ad", "keyBindSneak");
            Class<?> key = sneak.getType();
            forward = field(settings, key, "Y", "keyBindForward");
            back = field(settings, key, "aa", "keyBindBack");
            left = field(settings, key, "Z", "keyBindLeft");
            right = field(settings, key, "ab", "keyBindRight");
            jump = field(settings, key, "ac", "keyBindJump");
            pressed = field(key, boolean.class, "h", "pressed");
            down = method(key, boolean.class, "d", "isKeyDown");
            physical = method(settings, boolean.class, "a", "isKeyDown", key);
            if (!Modifier.isStatic(physical.getModifiers())) throw new NoSuchMethodException("physical key");
            grounded = field(player, boolean.class, "C", "onGround");
            riding = field(player, null, "m", "ridingEntity");
            capabilities = field(player, null, "bA", "capabilities");
            flying = field(capabilities.getType(), boolean.class, "b", "isFlying");
            alive = method(player, boolean.class, "ai", "isEntityAlive");
            spectator = method(player, boolean.class, "v", "isSpectator");
            water = method(player, boolean.class, "V", "isInWater");
            lava = method(player, boolean.class, "ab", "isInLava");
            yaw = field(player, float.class, "y", "rotationYaw");
            x = field(player, double.class, "s", "posX");
            y = field(player, double.class, "t", "posY");
            z = field(player, double.class, "u", "posZ");
            Class<?> shape = method(player, null, "aR", "getEntityBoundingBox").getReturnType();
            box = shape.getDeclaredConstructor(double.class, double.class, double.class,
                    double.class, double.class, double.class);
            box.setAccessible(true);
            collisions = method(world.getType(), List.class, "a", "getCollisionBoxes", shape);
        }

        boolean physical(Object key) throws ReflectiveOperationException {
            return (Boolean) physical.invoke(null, key);
        }

        boolean down(Object key) throws ReflectiveOperationException {
            return (Boolean) down.invoke(key);
        }

        int axis(Object settings, Field positive, Field negative) throws ReflectiveOperationException {
            return (down(positive.get(settings)) ? 1 : 0) - (down(negative.get(settings)) ? 1 : 0);
        }

        boolean canWalk(Object mc, Object player, Object settings) throws ReflectiveOperationException {
            Object caps = capabilities.get(player);
            return focus.getBoolean(mc) && screen.get(mc) == null && grounded.getBoolean(player)
                    && caps != null && !flying.getBoolean(caps) && riding.get(player) == null
                    && forward.get(settings) != null && back.get(settings) != null
                    && left.get(settings) != null && right.get(settings) != null
                    && jump.get(settings) != null && !down(jump.get(settings)) && (Boolean) alive.invoke(player)
                    && !(Boolean) spectator.invoke(player) && !(Boolean) water.invoke(player)
                    && !(Boolean) lava.invoke(player);
        }

        boolean atLedge(Object player, Object world, int forward, int left) throws ReflectiveOperationException {
            double angle = Math.toRadians(yaw.getFloat(player));
            double step = 0.32 / Math.hypot(forward, left);
            double px = x.getDouble(player) + step * (left * Math.cos(angle) - forward * Math.sin(angle));
            double pz = z.getDouble(player) + step * (forward * Math.cos(angle) + left * Math.sin(angle));
            double feet = y.getDouble(player);
            if (!Double.isFinite(px) || !Double.isFinite(pz) || !Double.isFinite(feet)) return false;
            // Test a small footprint below the projected position. A half-step
            // down still has support. Only block collisions count as a floor.
            Object probe = box.newInstance(px - .04, feet - .6, pz - .04, px + .04, feet - .001, pz + .04);
            Object support = collisions.invoke(world, probe);
            return support instanceof List && ((List<?>) support).isEmpty();
        }
    }

    private static final class BlockUse {
        final Field use, size;
        final Method held, item;
        final Class<?> block;

        BlockUse(Class<?> player, Class<?> settings, Class<?> key, Class<?> type)
                throws ReflectiveOperationException {
            use = field(settings, key, "ag", "keyBindUseItem");
            held = method(player, null, "bA", "getHeldItem");
            Class<?> stack = held.getReturnType();
            size = field(stack, int.class, "b", "stackSize");
            item = method(stack, null, "b", "getItem");
            block = type != null ? type : Class.forName("bA".equals(held.getName())
                    ? "yo" : "net.minecraft.item.ItemBlock", false, player.getClassLoader());
            if (!item.getReturnType().isAssignableFrom(block)) throw new NoSuchFieldException("block item");
        }

        boolean placing(Keys keys, Object player, Object settings) throws ReflectiveOperationException {
            Object action = use.get(settings);
            if (action == null || !keys.down(action)) return false;
            Object stack = held.invoke(player);
            return stack != null && size.getInt(stack) > 0 && block.isInstance(item.invoke(stack));
        }
    }

    private static Field field(Class<?> type, Class<?> expected, String obf, String named)
            throws NoSuchFieldException {
        for (String name : new String[]{obf, named}) {
            for (Class<?> current = type; current != null; current = current.getSuperclass()) {
                try {
                    Field f = current.getDeclaredField(name);
                    if (Modifier.isStatic(f.getModifiers()) || expected != null && f.getType() != expected) continue;
                    f.setAccessible(true);
                    return f;
                } catch (NoSuchFieldException missing) {
                    // Try the superclass or the mapped name.
                }
            }
        }
        throw new NoSuchFieldException(named);
    }

    private static Method method(Class<?> type, Class<?> result, String obf, String named, Class<?>... args)
            throws NoSuchMethodException {
        for (String name : new String[]{obf, named}) {
            for (Class<?> current = type; current != null; current = current.getSuperclass()) {
                try {
                    Method m = current.getDeclaredMethod(name, args);
                    if (result != null && m.getReturnType() != result) continue;
                    m.setAccessible(true);
                    return m;
                } catch (NoSuchMethodException missing) {
                    // Try the superclass or the mapped name.
                }
            }
        }
        throw new NoSuchMethodException(named);
    }
}
