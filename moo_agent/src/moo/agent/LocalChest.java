package moo.agent;

import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.List;

/** Standard shift-clicks in a survival chest opened by the player in a private world. */
final class LocalChest {
    static final int CHEST_STEALER = 1 << 17;
    private static final long OPEN_MS = 700;
    private Binding game;
    private Object world, owner, position, tile, gui, container, storage;
    private int window, nextSlot;
    private long closedAt, pauseStarted;
    private boolean opened;
    private ModuleOptions options = ModuleOptions.defaults();

    LocalChest(Class<?> minecraft, Class<?> player) {
        this(minecraft, player, new Class<?>[0]);
    }

    // Synthetic screens and input devices let tests run without Minecraft or LWJGL.
    LocalChest(Class<?> minecraft, Class<?> player, Class<?>... fixture) {
        try {
            game = new Binding(minecraft, player, fixture);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            // No fallback to a generic inventory or a screen identified by title.
        }
    }

    int supported() { return game == null ? 0 : CHEST_STEALER; }

    void configure(ModuleOptions opts) {
        options = opts == null ? ModuleOptions.defaults() : opts;
    }

    void release() {
        world = owner = position = tile = gui = container = storage = null;
        window = nextSlot = 0;
        opened = false;
    }

    void tick(Object minecraft, Object player, Object screen, int enabled, long nowMs) {
        if ((enabled & supported()) == 0 || minecraft == null || player == null) {
            release();
            return;
        }
        try {
            if (!game.privateSurvival(minecraft, player, screen) || !game.input.focused()) {
                release();
                return;
            }
            Object level = game.world.get(minecraft);
            Object inv = game.inventory.get(player);
            if (level == null || inv == null || game.cursor.invoke(inv) != null) {
                release();
                return;
            }
            if (screen == null) {
                if (gui != null || !game.focus.getBoolean(minecraft)
                        || game.open.get(player) != game.personal.get(player)) {
                    release();
                    return;
                }
                Object pos = game.target(game.hit.get(minecraft));
                Object chest = pos == null ? null : game.chest(level, pos);
                if (chest == null || game.viewers.getInt(chest) != 0) {
                    release();
                    return;
                }
                world = level;
                owner = player;
                position = pos;
                tile = chest;
                closedAt = nowMs;
                return;
            }
            // Never adopt a screen that was already open, a different window, or
            // a GUI whose opening cannot be linked to the observed physical chest.
            if (tile == null || level != world || player != owner || screen.getClass() != game.guiType
                    || (gui != null && gui != screen) || (!opened && (nowMs < closedAt || nowMs - closedAt > OPEN_MS))
                    || !game.inReach(minecraft, player, position) || game.chest(world, position) != tile) {
                release();
                return;
            }
            Object current = game.screenContainer.get(screen);
            if (current == null || current.getClass() != game.containerType || current != game.open.get(player)
                    || game.upper.get(screen) != inv || game.windowId.getInt(current) <= 0) {
                release();
                return;
            }
            Object lower = game.lower.get(screen);
            if (lower == null || lower.getClass() != game.storageType || lower != game.chestInventory.invoke(current)
                    || !"minecraft:chest".equals(game.type.invoke(lower))) {
                release();
                return;
            }
            if (gui == null) {
                gui = screen;
                container = current;
                storage = lower;
                window = game.windowId.getInt(container);
                pauseStarted = nowMs;
            }
            int users = game.viewers.getInt(tile);
            if (container != current || storage != lower || window != game.windowId.getInt(current)
                    || (users != 1 && (opened || users != 0))) {
                release();
                return;
            }
            // The client tile receives the opening event separately from the GUI.
            if (users == 0) return;
            opened = true;
            if (!game.input.idle()) {
                if (nextSlot > 0) release();
                else pauseStarted = nowMs;
                return;
            }
            if (nowMs < pauseStarted) {
                release();
                return;
            }
            if (nowMs - pauseStarted < options.get("chest_stealer", "delay_ms")) return;
            int size = (Integer) game.size.invoke(lower);
            List<?> slots = (List<?>) game.slots.get(current);
            if (!game.valid(slots, size, lower, inv) || (Integer) game.freeSlot.invoke(inv) < 0
                    || (nextSlot > 0 && game.stack.invoke(slots.get(nextSlot - 1)) != null)) {
                release();
                return;
            }
            for (int i = nextSlot; i < size; i++) {
                Object slot = slots.get(i);
                Object stack = game.stack.invoke(slot);
                if (stack == null) continue;
                int count = game.count.getInt(stack);
                if (count <= 0 || count > (Integer) game.limit.invoke(stack)
                        || game.stack.invoke(slot) != stack || game.cursor.invoke(inv) != null
                        || !game.privateSurvival(minecraft, player, screen) || game.world.get(minecraft) != level
                        || game.open.get(player) != current || game.windowId.getInt(current) != window
                        || !game.input.idle()) {
                    release();
                    return;
                }
                nextSlot = i + 1;
                pauseStarted = nowMs;
                game.shiftClick.invoke(screen, slot, i, 0, 1);
                return;
            }
            release();
        } catch (InvocationTargetException interruptedWindow) {
            // Disarm this window. A failing getter or click must never be
            // retried on the same chest, nor disable all subsequent chests.
            release();
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            release();
            game = null;
        }
    }

    private static final class Binding {
        final Class<?> guiType, containerType, slotType, storageType, tileType;
        final Field world, local, currentScreen, controller, hit, hitType, focus, viewers;
        final Field inventory, open, personal, screenContainer, windowId, slots, upper, lower, slotIndex, count;
        final Method single, server, shared, mode, alive, spectator, reach, trace, blockPos, state, block, id, tile;
        final Method cursor, freeSlot, chestInventory, type, size, matches, stack, limit, shiftClick;
        final IdleInput input;

        Binding(Class<?> mc, Class<?> player, Class<?>[] fixture) throws ReflectiveOperationException {
            String[] names = {"ayr", "xo", "yg", "bez", "aky", "org.lwjgl.opengl.Display",
                    "org.lwjgl.input.Keyboard", "org.lwjgl.input.Mouse"};
            Class<?>[] types = new Class<?>[names.length];
            for (int i = 0; i < names.length; i++) {
                types[i] = fixture.length == 0 ? Class.forName(names[i], false, mc.getClassLoader()) : fixture[i];
            }
            guiType = types[0];
            containerType = types[1];
            slotType = types[2];
            storageType = types[3];
            tileType = types[4];
            input = new IdleInput(types[5], types[6], types[7]);
            world = mc.getField("f");
            local = mc.getField("h");
            currentScreen = mc.getField("m");
            focus = mc.getField("r");
            single = mc.getMethod("F");
            server = mc.getMethod("G");
            shared = server.getReturnType().getMethod("b");
            controller = mc.getField("c");
            mode = controller.getType().getMethod("l");
            reach = controller.getType().getMethod("d");
            alive = player.getMethod("ai");
            spectator = player.getMethod("v");
            hit = mc.getField("s");
            hitType = hit.getType().getField("a");
            blockPos = hit.getType().getMethod("a");
            trace = player.getMethod("a", double.class, float.class);
            state = world.getType().getMethod("p", blockPos.getReturnType());
            block = state.getReturnType().getMethod("c");
            Class<?> blockType = block.getReturnType();
            id = blockType.getMethod("a", blockType);
            tile = world.getType().getMethod("s", blockPos.getReturnType());
            viewers = tileType.getField("l");
            inventory = player.getField("bi");
            open = player.getField("bk");
            personal = player.getField("bj");
            cursor = inventory.getType().getMethod("p");
            freeSlot = inventory.getType().getMethod("j");
            screenContainer = guiType.getField("h");
            upper = guiType.getDeclaredField("v");
            lower = guiType.getDeclaredField("w");
            upper.setAccessible(true);
            lower.setAccessible(true);
            windowId = containerType.getField("d");
            slots = containerType.getField("c");
            chestInventory = containerType.getMethod("e");
            type = storageType.getMethod("k");
            size = storageType.getMethod("o_");
            slotIndex = slotType.getField("e");
            matches = slotType.getMethod("a", slotType.getField("d").getType(), int.class);
            stack = slotType.getMethod("d");
            limit = stack.getReturnType().getMethod("c");
            count = stack.getReturnType().getField("b");
            shiftClick = screenContainer.getDeclaringClass().getDeclaredMethod("a", slotType, int.class, int.class, int.class);
            shiftClick.setAccessible(true);
        }

        boolean privateSurvival(Object mc, Object player, Object screen) throws ReflectiveOperationException {
            if (currentScreen.get(mc) != screen || player != local.get(mc) || !(Boolean) single.invoke(mc)) return false;
            Object integrated = server.invoke(mc), control = controller.get(mc);
            Object currentMode = control == null ? null : mode.invoke(control);
            return integrated != null && !(Boolean) shared.invoke(integrated)
                    && currentMode instanceof Enum && "SURVIVAL".equals(((Enum<?>) currentMode).name())
                    && (Boolean) alive.invoke(player) && !(Boolean) spectator.invoke(player);
        }

        Object target(Object result) throws ReflectiveOperationException {
            Object value = result == null ? null : hitType.get(result);
            return value instanceof Enum && "BLOCK".equals(((Enum<?>) value).name())
                    ? blockPos.invoke(result) : null;
        }

        boolean inReach(Object mc, Object player, Object pos) throws ReflectiveOperationException {
            float distance = (Float) reach.invoke(controller.get(mc));
            return distance > 0 && distance <= 4.5f && pos.equals(target(hit.get(mc)))
                    && pos.equals(target(trace.invoke(player, (double) distance, 1.0f)));
        }

        Object chest(Object level, Object pos) throws ReflectiveOperationException {
            Object actual = block.invoke(state.invoke(level, pos));
            if ((Integer) id.invoke(null, actual) != 54) return null;
            Object entity = tile.invoke(level, pos);
            return entity != null && entity.getClass() == tileType ? entity : null;
        }

        boolean valid(List<?> list, int size, Object storage, Object inv) throws ReflectiveOperationException {
            if ((size != 27 && size != 54) || list == null || list.size() != size + 36) return false;
            for (int i = 0; i < list.size(); i++) {
                Object slot = list.get(i);
                int index = i < size ? i : (i - size + 9) % 36;
                if (slot == null || slot.getClass() != slotType || slotIndex.getInt(slot) != i
                        || !(Boolean) matches.invoke(slot, i < size ? storage : inv, index)) return false;
            }
            return true;
        }
    }

    /** Shared by private inventory actions. Never record or consume input. */
    static final class IdleInput {
        private final Method focused, keyDown, buttonDown, buttons;

        IdleInput(Class<?> display, Class<?> keyboard, Class<?> mouse) throws NoSuchMethodException {
            focused = display.getMethod("isActive");
            keyDown = keyboard.getMethod("isKeyDown", int.class);
            buttonDown = mouse.getMethod("isButtonDown", int.class);
            buttons = mouse.getMethod("getButtonCount");
        }

        boolean focused() throws ReflectiveOperationException {
            return (Boolean) focused.invoke(null);
        }

        boolean idle() throws ReflectiveOperationException {
            if (!focused()) return false;
            int count = (Integer) buttons.invoke(null);
            if (count < 1) return false;
            for (int i = 0; i < count; i++) if ((Boolean) buttonDown.invoke(null, i)) return false;
            for (int i = 0; i < 256; i++) if ((Boolean) keyDown.invoke(null, i)) return false;
            return true;
        }
    }
}
