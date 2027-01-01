package moo.agent;

import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;

/** Only ordinary, short repeat-input pauses. Never touch GUI locks or player physics. */
final class LocalDelays {
    static final int PLACE = 2048, MINE = 4096, MISS = 8192, USE = 16384;
    private final Field left, right, controller, blockPause, stackSize;
    private final Method held, item, action;
    private final Class<?> blockItem;
    private AgentSettings.DelayLimits limits = AgentSettings.DelayLimits.DEFAULTS;
    private int available;

    LocalDelays(Class<?> game, Class<?> player) {
        this(game, player, null);
    }

    LocalDelays(Class<?> game, Class<?> player, Class<?> suppliedBlock) {
        left = field(game, int.class, "leftClickCounter", "ag");
        right = field(game, int.class, "rightClickDelayTimer", "ap");
        controller = field(game, null, "playerController", "c");
        blockPause = controller == null ? null : field(controller.getType(), int.class, "blockHitDelay", "g");
        held = method(player, "getHeldItem", "bZ");
        Class<?> stack = held == null ? null : held.getReturnType();
        stackSize = field(stack, int.class, "stackSize", "b");
        item = method(stack, "getItem", "b");
        action = method(stack, "getItemUseAction", "m");
        Class<?> block = suppliedBlock;
        if (block == null && item != null) {
            try {
                block = Class.forName(item.getReturnType().getName().equals("zw")
                        ? "yo" : "net.minecraft.item.ItemBlock", false, game.getClassLoader());
            } catch (ClassNotFoundException | RuntimeException | LinkageError ignored) {}
        }
        blockItem = block;
        if (left != null) available |= MISS;
        if (blockPause != null) available |= MINE;
        if (right != null && action != null && action.getReturnType().isEnum()) available |= USE;
        if (right != null && item != null && block != null && item.getReturnType().isAssignableFrom(block))
            available |= PLACE;
    }

    int supported() { return available; }

    void configure(AgentSettings.DelayLimits limits) {
        this.limits = limits == null ? AgentSettings.DelayLimits.DEFAULTS : limits;
    }

    void tick(Object game, Object player, int enabled, boolean attacking, boolean mining, boolean usingItem) {
        enabled &= available;
        if (game == null || player == null || enabled == 0 || usingItem) return;
        if (attacking && !mining && (enabled & MISS) != 0) {
            try {
                shorten(left, game, 10, limits.miss);
            } catch (ReflectiveOperationException | RuntimeException | LinkageError error) {
                available &= ~MISS;
            }
        }
        if (attacking && mining && (enabled & MINE) != 0) {
            try {
                Object active = controller.get(game);
                if (active != null) shorten(blockPause, active, 5, limits.mine);
            } catch (ReflectiveOperationException | RuntimeException | LinkageError error) {
                available &= ~MINE;
            }
        }
        int reading = enabled & (PLACE | USE);
        if (reading == 0 || mining) return;
        try {
            int delay = right.getInt(game);
            if (delay < 1 || delay > 4) return;
            Object stack = held.invoke(player);
            if (stack == null || (stackSize != null && stackSize.getInt(stack) <= 0)) return;
            if ((enabled & PLACE) != 0) {
                reading = PLACE;
                if (blockItem.isInstance(item.invoke(stack))) {
                    shorten(right, game, 4, limits.place);
                    return;
                }
            }
            if ((enabled & USE) != 0) {
                reading = USE;
                Object use = action.invoke(stack);
                if (!(use instanceof Enum)) return;
                String type = ((Enum<?>) use).name();
                if ("EAT".equals(type) || "DRINK".equals(type)) shorten(right, game, 4, limits.use);
            }
        } catch (InvocationTargetException transientStack) {
            // The stack may have changed while being read. Do not consume
            // cooldowns or retire either feature based on an individual item.
        } catch (ReflectiveOperationException | RuntimeException | LinkageError error) {
            available &= ~reading;
        }
    }

    private static void shorten(Field field, Object owner, int max, int target) throws IllegalAccessException {
        int original = field.getInt(owner);
        if (original > target && original <= max) field.setInt(owner, target);
    }

    private static Field field(Class<?> type, Class<?> expected, String... names) {
        for (String name : names) {
            for (Class<?> c = type; c != null; c = c.getSuperclass()) {
                try {
                    Field result = c.getDeclaredField(name);
                    if ((expected != null && expected != result.getType()) || Modifier.isStatic(result.getModifiers()))
                        continue;
                    result.setAccessible(true);
                    return result;
                } catch (NoSuchFieldException ignored) {
                } catch (RuntimeException | LinkageError unavailable) { return null; }
            }
        }
        return null;
    }

    private static Method method(Class<?> type, String... names) {
        if (type == null) return null;
        for (String name : names) {
            try {
                Method result = type.getMethod(name);
                if (Modifier.isStatic(result.getModifiers())) continue;
                result.setAccessible(true);
                return result;
            } catch (NoSuchMethodException ignored) {
            } catch (RuntimeException | LinkageError unavailable) { return null; }
        }
        return null;
    }
}
