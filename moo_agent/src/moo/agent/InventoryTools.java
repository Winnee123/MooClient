package moo.agent;

import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.List;

/** Number-key swaps in the player's own open survival inventory, on the game thread. */
final class InventoryTools {
    static final int REFILL = 32768, INV_MANAGER = 65536;
    private static final int PACK = 9, BAR = 36, END = 45;
    private static final long INTERVAL_MS = 200L;

    private Binding game;
    private LocalChest.IdleInput input;
    private Object activeScreen, activePlayer, interruptedScreen;
    private long lastCheck;
    private ModuleOptions options = ModuleOptions.defaults();

    InventoryTools(Class<?> minecraft, Class<?> player) {
        this(minecraft, player, null, null, null, null);
    }

    // The fixture supplies its own vanilla-shaped classes without loading a game.
    InventoryTools(Class<?> minecraft, Class<?> player, Class<?> screen, Class<?> container, Class<?> slot,
                   Class<?> controls) {
        try {
            ClassLoader loader = minecraft.getClassLoader();
            game = new Binding(minecraft, player,
                    screen != null ? screen : Class.forName("azc", false, loader),
                    container != null ? container : Class.forName("xy", false, loader),
                    slot != null ? slot : Class.forName("yg", false, loader));
            input = controls == null
                    ? new LocalChest.IdleInput(Class.forName("org.lwjgl.opengl.Display", false, loader),
                        Class.forName("org.lwjgl.input.Keyboard", false, loader),
                        Class.forName("org.lwjgl.input.Mouse", false, loader))
                    : new LocalChest.IdleInput(controls, controls, controls);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            // An unknown screen or inventory layout cannot be operated safely.
        }
    }

    int supported() {
        return game == null || input == null ? 0 : REFILL | INV_MANAGER;
    }

    void configure(ModuleOptions opts) {
        options = opts == null ? ModuleOptions.defaults() : opts;
    }

    boolean privateWorld(Object minecraft) {
        if (game == null || minecraft == null) return false;
        try {
            return game.privateWorld(minecraft);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            return false;
        }
    }

    void release() {
        activeScreen = activePlayer = interruptedScreen = null;
    }

    void tick(Object minecraft, Object player, Object screen, int enabled, long nowMs) {
        if ((enabled & supported()) == 0 || minecraft == null || player == null
                || screen == null || screen.getClass() != game.screenType) {
            release();
            return;
        }
        if (screen == interruptedScreen) return;
        interruptedScreen = null;
        try {
            if (!game.ready(minecraft, player, screen) || !input.focused()) {
                release();
                return;
            }
            if (screen != activeScreen || player != activePlayer || nowMs < lastCheck) {
                activePlayer = player;
                activeScreen = screen;
                lastCheck = nowMs;
                return;
            }
            if (nowMs - lastCheck < INTERVAL_MS) return;
            lastCheck = nowMs;
            if (!input.idle()) return;
            Object inventory = game.inventory.get(player);
            List<?> slots = game.checkedSlots(screen, inventory);
            if (slots == null) return;
            int selected = game.selected.getInt(inventory);
            if (selected < 0 || selected >= END - BAR) return;
            if ((enabled & REFILL) != 0 && refill(minecraft, slots, selected)) return;
            if ((enabled & INV_MANAGER) != 0) compact(minecraft, slots, selected);
        } catch (InvocationTargetException interruptedWindow) {
            release();
            interruptedScreen = screen;
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            release();
            // Inventory swaps failed. Other private modules still need
            // the independently checked private-world condition.
            input = null;
        }
    }

    private boolean readyToSwap(Object minecraft, List<?> slots, int selected) throws ReflectiveOperationException {
        if (activePlayer == null || activeScreen == null || !game.ready(minecraft, activePlayer, activeScreen)) return false;
        Object inventory = game.inventory.get(activePlayer);
        return selected == game.selected.getInt(inventory)
                && slots == game.checkedSlots(activeScreen, inventory) && input.idle();
    }

    private boolean refill(Object minecraft, List<?> slots, int selected) throws ReflectiveOperationException {
        int threshold = options.get("refill", "threshold");
        for (int bar = BAR; bar < END; bar++) {
            Object target = game.stack.invoke(slots.get(bar));
            if (target == null) continue;
            int largest = game.count.getInt(target), limit = (Integer) game.limit.invoke(target);
            if (largest <= 0 || largest >= limit || largest * 100L > limit * (long) threshold) continue;
            int original = largest;
            int source = -1;
            Object chosen = null;
            for (int i = PACK; i < BAR; i++) {
                Object candidate = game.stack.invoke(slots.get(i));
                if (candidate == null) continue;
                int count = game.count.getInt(candidate);
                if (count > largest && count <= limit && game.sameKind(candidate, target)) {
                    largest = count;
                    source = i;
                    chosen = candidate;
                }
            }
            if (source >= 0) {
                if (target == game.stack.invoke(slots.get(bar)) && chosen == game.stack.invoke(slots.get(source))
                        && game.count.getInt(target) == original && game.count.getInt(chosen) == largest
                        && readyToSwap(minecraft, slots, selected)) {
                    game.swap(activeScreen, slots, source, bar);
                }
                // A stale snapshot also ends this sample. Never pass it on to compaction.
                return true;
            }
        }
        return false;
    }

    private void compact(Object minecraft, List<?> slots, int selected) throws ReflectiveOperationException {
        int spare = BAR;
        while (spare < END && (spare == BAR + selected || game.stack.invoke(slots.get(spare)) != null)) spare++;
        if (spare == END) return;

        // Fill the earliest gap from the next occupied slot, preserving order.
        // A spare number key keeps the mouse cursor empty even if the screen closes.
        int gap = -1;
        int end = Math.min(BAR, PACK + 9 * options.get("inv_manager", "rows"));
        for (int i = PACK; i < end; i++) {
            Object stack = game.stack.invoke(slots.get(i));
            if (stack == null) {
                if (gap < 0) gap = i;
            } else if (gap >= 0) {
                int count = game.count.getInt(stack);
                if (count <= 0 || count > (Integer) game.limit.invoke(stack)
                        || stack != game.stack.invoke(slots.get(i)) || game.stack.invoke(slots.get(spare)) != null
                        || !readyToSwap(minecraft, slots, selected)) return;
                game.swap(activeScreen, slots, i, spare);
                if (!readyToSwap(minecraft, slots, selected)) return;
                Object moved = game.stack.invoke(slots.get(spare));
                if (moved != null && count == game.count.getInt(moved) && game.sameKind(stack, moved)
                        && game.stack.invoke(slots.get(i)) == null && game.stack.invoke(slots.get(gap)) == null) {
                    game.swap(activeScreen, slots, gap, spare);
                }
                return;
            }
        }
    }

    private static final class Binding {
        final Class<?> screenType, containerType, slotType;
        final Field currentScreen, localPlayer, inventory, baseContainer, openContainer, selected;
        final Field screenContainer, windowId, slots, slotInventory, slotId, count;
        final Method singleplayer, server, shared, cursor, stack, limit, sameItem, sameTags, mouseClick, matches;

        Binding(Class<?> mc, Class<?> player, Class<?> screen, Class<?> container, Class<?> slot)
                throws ReflectiveOperationException {
            screenType = screen;
            containerType = container;
            slotType = slot;
            currentScreen = mc.getField("m");
            localPlayer = mc.getField("h");
            singleplayer = mc.getMethod("F");
            server = mc.getMethod("G");
            shared = server.getReturnType().getMethod("b");
            inventory = player.getField("bi");
            baseContainer = player.getField("bj");
            openContainer = player.getField("bk");
            cursor = inventory.getType().getMethod("p");
            selected = inventory.getType().getField("c");
            screenContainer = screen.getField("h");
            windowId = container.getField("d");
            slots = container.getField("c");
            slotInventory = slot.getField("d");
            slotId = slot.getField("e");
            matches = slot.getMethod("a", slotInventory.getType(), int.class);
            stack = slot.getMethod("d");
            Class<?> itemStack = stack.getReturnType();
            count = itemStack.getField("b");
            limit = itemStack.getMethod("c");
            sameItem = itemStack.getMethod("c", itemStack, itemStack);
            sameTags = itemStack.getMethod("a", itemStack, itemStack);
            mouseClick = screenContainer.getDeclaringClass().getDeclaredMethod("a", slot, int.class, int.class, int.class);
            mouseClick.setAccessible(true);
        }

        boolean privateWorld(Object mc) throws ReflectiveOperationException {
            if (!(Boolean) singleplayer.invoke(mc)) return false;
            Object integrated = server.invoke(mc);
            return integrated != null && !(Boolean) shared.invoke(integrated);
        }

        boolean ready(Object mc, Object player, Object screen) throws ReflectiveOperationException {
            if (currentScreen.get(mc) != screen || localPlayer.get(mc) != player || !privateWorld(mc)) return false;
            Object container = screenContainer.get(screen), inv = inventory.get(player);
            return container != null && container.getClass() == containerType
                    && container == baseContainer.get(player) && container == openContainer.get(player)
                    && windowId.getInt(container) == 0 && inv != null && cursor.invoke(inv) == null;
        }

        List<?> checkedSlots(Object screen, Object inv) throws ReflectiveOperationException {
            List<?> list = (List<?>) slots.get(screenContainer.get(screen));
            if (list == null || list.size() != END) return null;
            for (int i = PACK; i < END; i++) {
                Object slot = list.get(i);
                if (slot == null || slot.getClass() != slotType || slotInventory.get(slot) != inv
                        || slotId.getInt(slot) != i || !(Boolean) matches.invoke(slot, inv, i % 36)) return null;
            }
            return list;
        }

        boolean sameKind(Object a, Object b) throws ReflectiveOperationException {
            return (Boolean) sameItem.invoke(null, a, b) && (Boolean) sameTags.invoke(null, a, b);
        }

        void swap(Object screen, List<?> list, int source, int bar) throws ReflectiveOperationException {
            mouseClick.invoke(screen, list.get(source), source, bar - BAR, 2);
        }
    }
}
