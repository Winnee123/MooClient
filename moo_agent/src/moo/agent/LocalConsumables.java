package moo.agent;

import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

/** Holds the ordinary Use binding in a private integrated world, on the client thread. */
final class LocalConsumables {
    static final int AUTO_SOUP = 1 << 29, AUTO_POT = 1 << 30;
    private static final long IDLE_MS = 500, START_MS = 450, TIMEOUT_MS = 3000;

    private Binding game;
    private Object inventory, level, options, use, held;
    private int previous, selected, mode, attempted;
    private long readyAt, started;
    private boolean consuming;
    private ModuleOptions config = ModuleOptions.defaults();

    LocalConsumables(Class<?> minecraft, Class<?> player, Class<?> settings) {
        try {
            game = new Binding(minecraft, player, settings);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            // Unknown versions and key layouts stay disabled.
        }
    }

    int supported() {
        return game == null ? 0 : AUTO_SOUP | AUTO_POT;
    }

    void configure(ModuleOptions opts) {
        config = opts == null ? ModuleOptions.defaults() : opts;
    }

    void tick(Object minecraft, Object player, Object settings, int enabled, long nowMs) {
        int allowed = enabled & supported();
        if (allowed == 0 || minecraft == null || player == null || settings == null) {
            release();
            return;
        }
        try {
            if (!game.ready(minecraft, player, settings)) {
                release();
                return;
            }
            Object world = game.world.get(minecraft);
            Object inv = game.inventory.get(player);
            Object key = game.use.get(settings);
            if (world == null || inv == null || key == null) {
                release();
                return;
            }
            if (inventory != inv || level != world || options != settings || key != use) {
                release();
                if (game == null) return;
                inventory = inv;
                level = world;
                options = settings;
                use = key;
                selected = game.selected.getInt(inv);
                readyAt = nowMs + IDLE_MS;
            }

            int slot = game.selected.getInt(inv);
            boolean selectedOnly = config.on("auto_soup", "selected_only");
            int needed = game.needed(player, allowed, config.get("auto_pot", "health"));
            attempted &= needed;
            Object[] stacks = (Object[]) game.contents.get(inv);
            if (slot < 0 || slot >= 9 || stacks == null || stacks.length < 9) {
                release();
                return;
            }
            if (slot != selected || game.intervening(settings, use)) {
                if (mode != 0) attempted |= needed;
                stop();
                selected = game.selected.getInt(inv);
                readyAt = nowMs + IDLE_MS;
                return;
            }

            Object inUse = game.using.invoke(player);
            if (mode != 0) {
                long elapsed = nowMs - started;
                if (inUse == held) consuming = true;
                if ((needed & mode) == 0 || stacks[slot] != held || game.kind(held) != mode
                        || (mode == AUTO_SOUP && selectedOnly && previous != selected)
                        || !game.pressed.getBoolean(use) || elapsed < 0 || elapsed >= TIMEOUT_MS
                        || (inUse != null && inUse != held)
                        || (inUse == null && (consuming || elapsed >= START_MS || !game.clear(minecraft)))) {
                    stop();
                    readyAt = nowMs + IDLE_MS;
                }
                return;
            }
            if (inUse != null || game.pressed.getBoolean(use) || !game.clear(minecraft)) {
                readyAt = nowMs + IDLE_MS;
                return;
            }
            int wanted = needed & ~attempted;
            if (wanted == 0 || nowMs < readyAt) return;

            // Prefer healing, then food. Inspect only the nine visible slots.
            int choice = -1, chosenKind = 0;
            Object candidate = null;
            for (int i = 0; i < 9; i++) {
                int allowedHere = selectedOnly && i != 0 ? wanted & ~AUTO_SOUP : wanted;
                if (allowedHere == 0) break;
                int index = (slot + i) % 9;
                Object stack = stacks[index];
                int kind = game.kind(stack) & allowedHere;
                if (kind == AUTO_POT || (kind == AUTO_SOUP && choice < 0)) {
                    choice = index;
                    chosenKind = kind;
                    candidate = stack;
                    if (kind == AUTO_POT) break;
                }
            }
            if (choice < 0) return;
            // A changing stack must not press Use with mode == 0. That state
            // has no ownership record and stop() could never release the key.
            if (game.kind(candidate) != chosenKind || game.contents.get(inv) != stacks
                    || stacks[choice] != candidate || game.inventory.get(player) != inv
                    || game.selected.getInt(inv) != slot || game.world.get(minecraft) != world
                    || game.use.get(settings) != key || game.pressed.getBoolean(key)
                    || game.intervening(settings, key) || !game.ready(minecraft, player, settings)
                    || game.using.invoke(player) != null || !game.clear(minecraft)) {
                readyAt = nowMs + IDLE_MS;
                return;
            }
            previous = slot;
            selected = choice;
            held = candidate;
            mode = chosenKind;
            attempted |= mode; // One attempt per hunger or low-health episode.
            started = nowMs;
            if (choice != slot) game.selected.setInt(inv, choice);
            game.pressed.setBoolean(use, true);
        } catch (InvocationTargetException transientSample) {
            // A changing stack or use state interrupts this attempt. Keep
            // the episode guard so it cannot restart on the next sample.
            stop();
            readyAt = nowMs + IDLE_MS;
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            release();
            game = null;
        }
    }

    private void stop() {
        if (mode == 0) return;
        boolean physical = false, manualSlot = false;
        try {
            physical = (Boolean) game.physical.invoke(null, use);
            manualSlot = game.busy(((Object[]) game.hotbar.get(options))[selected]);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            // The input system may be shutting down. Release our own hold.
        }
        try {
            if (!physical) {
                game.pressed.setBoolean(use, false);
                if (!manualSlot && previous != selected && game.selected.getInt(inventory) == selected) {
                    game.selected.setInt(inventory, previous);
                    selected = previous;
                }
            }
        } catch (IllegalAccessException | RuntimeException | LinkageError unavailable) {
            game = null;
        } finally {
            held = null;
            mode = 0;
            consuming = false;
        }
    }

    void release() {
        stop();
        inventory = level = options = use = null;
        attempted = 0;
    }

    private static final class Binding {
        final Field world, local, options, screen, focus, hit, hitType, capabilities, creative;
        final Field inventory, contents, selected, count, use, attack, drop, pick, hotbar, pressed, pending;
        final Method singleplayer, server, shared, alive, spectator, using, canEat, health, maximum;
        final Method physical, getItem, itemId, metadata, tagged;

        Binding(Class<?> mc, Class<?> player, Class<?> settings) throws ReflectiveOperationException {
            world = mc.getField("f");
            local = mc.getField("h");
            options = mc.getField("t");
            screen = mc.getField("m");
            focus = mc.getField("r");
            hit = mc.getField("s");
            hitType = hit.getType().getField("a");
            singleplayer = mc.getMethod("F");
            server = mc.getMethod("G");
            shared = server.getReturnType().getMethod("b");
            capabilities = player.getField("bA");
            creative = capabilities.getType().getField("d");
            alive = player.getMethod("ai");
            spectator = player.getMethod("v");
            using = player.getMethod("bQ");
            canEat = player.getMethod("j", boolean.class);
            health = player.getMethod("bn");
            maximum = player.getMethod("bu");
            inventory = player.getField("bi");
            contents = inventory.getType().getField("a");
            selected = inventory.getType().getField("c");
            Class<?> stack = contents.getType().getComponentType();
            count = stack.getField("b");
            getItem = stack.getMethod("b");
            Class<?> item = getItem.getReturnType();
            itemId = item.getMethod("b", item);
            metadata = stack.getMethod("i");
            tagged = stack.getMethod("n");
            use = settings.getField("ag");
            attack = settings.getField("ai");
            drop = settings.getField("ah");
            pick = settings.getField("aj");
            hotbar = settings.getField("aw");
            Class<?> key = use.getType();
            physical = settings.getMethod("a", key);
            pressed = key.getDeclaredField("h");
            pending = key.getDeclaredField("i");
            pressed.setAccessible(true);
            pending.setAccessible(true);
            if (pressed.getType() != boolean.class || pending.getType() != int.class
                    || selected.getType() != int.class || !hitType.getType().isEnum()
                    || using.getReturnType() != stack) throw new NoSuchFieldException("Consumable controls");
        }

        boolean ready(Object mc, Object player, Object settings) throws ReflectiveOperationException {
            if (local.get(mc) != player || options.get(mc) != settings || !focus.getBoolean(mc)
                    || screen.get(mc) != null || !(Boolean) singleplayer.invoke(mc)) return false;
            Object integrated = server.invoke(mc), caps = capabilities.get(player);
            return integrated != null && !(Boolean) shared.invoke(integrated)
                    && caps != null && !creative.getBoolean(caps)
                    && (Boolean) alive.invoke(player) && !(Boolean) spectator.invoke(player);
        }

        boolean clear(Object mc) throws ReflectiveOperationException {
            Object target = hit.get(mc);
            Object type = target == null ? null : hitType.get(target);
            return type instanceof Enum && "MISS".equals(((Enum<?>) type).name());
        }

        boolean manual(Object key) throws ReflectiveOperationException {
            return pending.getInt(key) != 0 || (Boolean) physical.invoke(null, key);
        }

        boolean busy(Object key) throws ReflectiveOperationException {
            return key == null || pressed.getBoolean(key) || manual(key);
        }

        boolean intervening(Object settings, Object key) throws ReflectiveOperationException {
            Object[] slots = (Object[]) hotbar.get(settings);
            if (slots == null || slots.length != 9 || manual(key) || busy(attack.get(settings))
                    || busy(drop.get(settings)) || busy(pick.get(settings))) return true;
            for (Object slot : slots) if (busy(slot)) return true;
            return false;
        }

        int needed(Object player, int allowed, int healthPercent) throws ReflectiveOperationException {
            int result = 0;
            if ((allowed & AUTO_SOUP) != 0 && (Boolean) canEat.invoke(player, false)) result |= AUTO_SOUP;
            if ((allowed & AUTO_POT) != 0) {
                float hp = (Float) health.invoke(player), max = (Float) maximum.invoke(player);
                if (Float.isFinite(max) && hp > 0 && hp * 100.0 <= max * (double) healthPercent) result |= AUTO_POT;
            }
            return result;
        }

        int kind(Object stack) throws ReflectiveOperationException {
            if (stack == null || count.getInt(stack) != 1 || (Boolean) tagged.invoke(stack)) return 0;
            int id = (Integer) itemId.invoke(null, getItem.invoke(stack));
            int data = (Integer) metadata.invoke(stack);
            // Vanilla 1.8.9 mushroom stew and regular Instant Health I / II only.
            if (id == 282 && data == 0) return AUTO_SOUP;
            return id == 373 && (data == 0x2005 || data == 0x2025) ? AUTO_POT : 0;
        }
    }
}
