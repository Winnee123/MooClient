package moo.agent;

import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

/** Changes only the selected hotbar index on the game thread. Never moves items. */
final class Quickbar {
    static final int AUTO_TOOL = 4, AUTO_WEAPON = 8;
    private static final int SLOTS = 9;

    private Bar bar;
    private Tools tools;
    private Swords swords;
    private ModuleOptions preferences = ModuleOptions.defaults();
    private Object owner;
    private int original, expected, selection;
    private boolean manual;

    Quickbar(Class<?> minecraft, Class<?> player) {
        this(minecraft, player, null);
    }

    // A synthetic game can supply its own sword class without a Minecraft JAR.
    Quickbar(Class<?> minecraft, Class<?> player, Class<?> swordClass) {
        try {
            bar = new Bar(player);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            return;
        }
        try {
            tools = new Tools(minecraft, bar.stack);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            // Missing block mappings need not disable sword selection.
        }
        try {
            swords = new Swords(bar.getItem.getReturnType(), swordClass);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            // Tool selection remains independent of the sword class.
        }
    }

    int supported() {
        return bar == null ? 0 : (tools == null ? 0 : AUTO_TOOL) | (swords == null ? 0 : AUTO_WEAPON);
    }

    void configure(ModuleOptions opts) {
        preferences = opts == null ? ModuleOptions.defaults() : opts;
    }

    private boolean restoreSelection() {
        if (selection == AUTO_TOOL) return preferences.on("auto_tool", "restore");
        if (selection == AUTO_WEAPON) return preferences.on("auto_weapon", "restore");
        return true;
    }

    void tick(Object minecraft, Object player, int enabled, boolean attacking,
              boolean mining, boolean pointingAtPlayer) {
        int allowed = enabled & supported();
        if (allowed == 0 || minecraft == null || player == null || (!attacking && owner == null)) {
            release();
            return;
        }
        int mode = allowed & (mining ? AUTO_TOOL : pointingAtPlayer ? AUTO_WEAPON : 0);
        try {
            Object inventory = bar.inventory.get(player);
            if (owner != inventory) release();
            if (!attacking) {
                // Only a normal button release may leave our slot selected.
                // Disabling, losing focus and changing worlds still restore it.
                release((allowed & selection) == 0 || restoreSelection());
                return;
            }
            if (inventory == null || manual) return;
            int current = bar.selected.getInt(inventory);
            if (owner == null) {
                if (current < 0 || current >= SLOTS) return;
                owner = inventory;
                original = expected = current;
            } else if (current != expected) {
                // Any outside selection wins for the rest of this button press,
                // even when the crosshair passes over another block or player.
                manual = true;
                return;
            }
            if (mode == 0) {
                // Keep the sword through brief misses during one held attack.
                if (!mining && (allowed & selection) != 0
                        && (selection == AUTO_WEAPON || !restoreSelection())) return;
                select(original, 0);
                return;
            }
            Object[] stacks = (Object[]) bar.contents.get(owner);
            if (stacks == null || stacks.length < SLOTS) {
                release();
                return;
            }
            int slot;
            try {
                slot = mode == AUTO_TOOL ? toolSlot(minecraft, stacks) : swordSlot(stacks);
            } catch (InvocationTargetException transientTarget) {
                // The block can disappear while resolving it. Keep watching
                // for a manual change until the player releases attack.
                slot = original;
            }
            select(slot, mode);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            release();
            if (mode == AUTO_TOOL) tools = null;
            else if (mode == AUTO_WEAPON) swords = null;
            else bar = null;
        }
    }

    private void select(int slot, int mode) throws IllegalAccessException {
        if (slot != expected) {
            if (bar.selected.getInt(owner) != expected) {
                manual = true;
                return;
            }
            bar.selected.setInt(owner, slot);
            expected = slot;
        }
        selection = mode;
    }

    void release() {
        release(true);
    }

    private void release(boolean restore) {
        if (owner == null) return;
        try {
            if (restore && !manual && expected != original && bar.selected.getInt(owner) == expected) {
                bar.selected.setInt(owner, original);
            }
        } catch (IllegalAccessException | RuntimeException | LinkageError unavailable) {
            bar = null;
        } finally {
            owner = null;
            manual = false;
            selection = 0;
        }
    }

    private int toolSlot(Object minecraft, Object[] stacks) throws ReflectiveOperationException {
        Object block = tools.block(minecraft);
        if (block == null) return original;
        Object material = tools.material.invoke(block);
        if (material == null) return original;
        boolean requiresTool = !(Boolean) tools.bareHands.invoke(material);
        int minimum = preferences.get("auto_tool", "min_durability");
        // A harvestable block needs a valid tool even at bare-hand speed.
        float best = requiresTool ? 0.0f : 1.0f;
        int result = original;
        for (int i = 0; i < SLOTS; i++) {
            // Visit the player's own selection first, so ties never force a switch.
            int slot = (original + i) % SLOTS;
            Object stack = stacks[slot];
            try {
                Object item = bar.usableItem(stack, minimum);
                if (item == null || (swords != null && swords.type.isInstance(item))) continue;
                if (requiresTool && !(Boolean) tools.harvest.invoke(stack, block)) continue;
                float speed = (Float) tools.strength.invoke(stack, block);
                if (Float.isFinite(speed) && speed > best) {
                    best = speed;
                    result = slot;
                }
            } catch (InvocationTargetException transientStack) {
                // A single unreadable stack should not invalidate the hotbar.
                continue;
            }
        }
        return result;
    }

    private int swordSlot(Object[] stacks) throws ReflectiveOperationException {
        int minimum = preferences.get("auto_weapon", "min_durability");
        float best = -1.0f;
        int result = original;
        for (int i = 0; i < SLOTS; i++) {
            int slot = (original + i) % SLOTS;
            try {
                Object item = bar.usableItem(stacks[slot], minimum);
                if (!swords.type.isInstance(item)) continue;
                if (slot == original) return original;
                float damage = (Float) swords.damage.invoke(item);
                if (Float.isFinite(damage) && damage > best) {
                    best = damage;
                    result = slot;
                }
            } catch (InvocationTargetException transientStack) {
                continue;
            }
        }
        return result;
    }

    private static final class Bar {
        final Field inventory, contents, selected, count;
        final Class<?> stack;
        final Method getItem, damageable, damage, durability;

        Bar(Class<?> player) throws ReflectiveOperationException {
            inventory = field(player, "bi", "inventory");
            contents = field(inventory.getType(), "a", "mainInventory");
            selected = field(inventory.getType(), "c", "currentItem");
            stack = contents.getType().getComponentType();
            if (stack == null || stack.isPrimitive() || selected.getType() != int.class)
                throw new NoSuchFieldException("Hotbar layout");
            count = field(stack, "b", "stackSize");
            if (count.getType() != int.class) throw new NoSuchFieldException("Stack size");
            getItem = method(stack, null, "b", "getItem");
            damageable = method(stack, boolean.class, "e", "isItemStackDamageable");
            damage = method(stack, int.class, "h", "getItemDamage");
            durability = method(stack, int.class, "j", "getMaxDamage");
        }

        Object usableItem(Object stack, int minimum) throws ReflectiveOperationException {
            if (stack == null || count.getInt(stack) <= 0) return null;
            Object item = getItem.invoke(stack);
            if (item == null) return null;
            if ((Boolean) damageable.invoke(stack)
                    && (Integer) durability.invoke(stack) - (Integer) damage.invoke(stack) < minimum) return null;
            return item;
        }
    }

    private static final class Tools {
        final Field world, hit;
        final Method position, state, block, material, bareHands, strength, harvest;

        Tools(Class<?> minecraft, Class<?> stack) throws ReflectiveOperationException {
            world = field(minecraft, "f", "theWorld");
            hit = field(minecraft, "s", "objectMouseOver");
            position = method(hit.getType(), null, "a", "getBlockPos");
            state = method(world.getType(), null, "p", "getBlockState", position.getReturnType());
            block = method(state.getReturnType(), null, "c", "getBlock");
            Class<?> type = block.getReturnType();
            material = method(type, null, "t", "getMaterial");
            bareHands = method(material.getReturnType(), boolean.class, "l", "isToolNotRequired");
            strength = method(stack, float.class, "a", "getStrVsBlock", type);
            harvest = method(stack, boolean.class, "b", "canHarvestBlock", type);
        }

        Object block(Object minecraft) throws ReflectiveOperationException {
            Object level = world.get(minecraft), target = hit.get(minecraft);
            if (level == null || target == null) return null;
            Object pos = position.invoke(target);
            Object current = pos == null ? null : state.invoke(level, pos);
            return current == null ? null : block.invoke(current);
        }
    }

    private static final class Swords {
        final Class<?> type;
        final Method damage;

        Swords(Class<?> item, Class<?> supplied) throws ReflectiveOperationException {
            type = supplied != null ? supplied : Class.forName(
                    "zw".equals(item.getName()) ? "aay" : "net.minecraft.item.ItemSword",
                    false, item.getClassLoader());
            if (!item.isAssignableFrom(type)) throw new ClassNotFoundException("Sword");
            damage = method(type, float.class, "g", "getDamageVsEntity");
        }
    }

    private static Field field(Class<?> type, String obfuscated, String mapped) throws NoSuchFieldException {
        try { return type.getField(obfuscated); }
        catch (NoSuchFieldException missing) { return type.getField(mapped); }
    }

    private static Method method(Class<?> type, Class<?> result, String obfuscated, String mapped,
                                 Class<?>... parameters) throws NoSuchMethodException {
        Method value;
        try { value = type.getMethod(obfuscated, parameters); }
        catch (NoSuchMethodException missing) { value = type.getMethod(mapped, parameters); }
        if (result != null && value.getReturnType() != result) throw new NoSuchMethodException(mapped);
        return value;
    }
}
