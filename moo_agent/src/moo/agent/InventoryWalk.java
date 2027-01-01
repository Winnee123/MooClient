package moo.agent;

import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.Arrays;

/** Routes only real directional key presses. Never sets speed or position. */
final class InventoryWalk {
    static final int INV_WALK = 262144;
    static final int NULL_MOVE = 524288;

    private Bindings keys;
    private ModuleOptions preferences = ModuleOptions.defaults();
    private final Object[] direction = new Object[4];
    private final boolean[] physical = new boolean[4];
    private final boolean[] previous = new boolean[4];
    private final boolean[] changed = new boolean[4];
    private final int[] preferred = {-1, -1};
    private int mode;
    private Object game, owner, options;

    InventoryWalk(Class<?> minecraft, Class<?> player, Class<?> settings) {
        this(minecraft, player, settings, null, null);
    }

    InventoryWalk(Class<?> minecraft, Class<?> player, Class<?> settings, Class<?> inventory, Class<?> display) {
        try {
            keys = new Bindings(minecraft, player, settings, inventory, display);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            // Other modules remain available on a client with different key bindings.
        }
    }

    int supported() {
        return keys == null ? 0 : NULL_MOVE | (keys.inventory == null ? 0 : INV_WALK);
    }

    void configure(ModuleOptions opts) {
        preferences = opts == null ? ModuleOptions.defaults() : opts;
    }

    void tick(Object minecraft, Object player, Object settings, Object screen, int enabled) {
        if ((enabled & supported()) == 0 || minecraft == null || player == null || settings == null) {
            release();
            return;
        }
        try {
            int next = 0;
            if (keys.screen.get(minecraft) == screen && keys.active()
                    && (Boolean) keys.alive.invoke(player) && !(Boolean) keys.spectator.invoke(player)) {
                if (screen == null && keys.focus.getBoolean(minecraft)) {
                    next = enabled & NULL_MOVE;
                } else if (screen != null && screen.getClass() == keys.inventory) {
                    // Exact survival inventory only. Never type or walk in creative
                    // search, containers, chat, books, or modded inventory subclasses.
                    next = enabled & INV_WALK;
                }
            }
            boolean sameSession = owner == player && game == minecraft && options == settings;
            if (next != mode || !sameSession) {
                release(sameSession && mode == INV_WALK && screen == null);
            }
            if (next == 0 || keys == null) return;
            mode = next;
            owner = player;
            game = minecraft;
            options = settings;
            for (int i = 0; i < direction.length; i++) {
                Object key = keys.movement[i].get(settings);
                if (key == null || (direction[i] != null && direction[i] != key)) {
                    release();
                    return;
                }
                direction[i] = key;
                physical[i] = keys.physical(key);
            }
            String module = mode == INV_WALK ? "inv_walk" : "null_move";
            boolean forwardBack = preferences.on(module, "forward_back");
            boolean strafe = preferences.on(module, "strafe");
            if (mode == INV_WALK) {
                for (int i = 0; i < direction.length; i++) {
                    boolean active = physical[i] && (i < 2 ? forwardBack : strafe);
                    if (active && !keys.pressed.getBoolean(direction[i])) {
                        keys.pressed.setBoolean(direction[i], true);
                        changed[i] = true;
                    } else if (!active && changed[i]) {
                        keys.pressed.setBoolean(direction[i], false);
                        changed[i] = false;
                    }
                }
            } else {
                reconcilePair(0, forwardBack);
                reconcilePair(2, strafe);
            }
            System.arraycopy(physical, 0, previous, 0, physical.length);
        } catch (InvocationTargetException transientInput) {
            // A temporary display or input failure cannot establish focus.
            // Release our keys now and recheck the same bindings next tick.
            release();
        } catch (ReflectiveOperationException | RuntimeException | LinkageError invalid) {
            release();
            keys = null;
        }
    }

    private void reconcilePair(int first, boolean enabled) throws IllegalAccessException {
        int second = first + 1;
        int pair = first / 2;
        if (!enabled || !physical[first] || !physical[second]) {
            preferred[pair] = -1;
        } else if (previous[first] != previous[second]) {
            // Both pressed between samples is ambiguous. Let vanilla resolve it.
            preferred[pair] = previous[first] ? second : first;
        }
        int newest = preferred[pair];
        boolean valid = newest >= 0 && keys.pressed.getBoolean(direction[newest]);
        for (int i = first; i <= second; i++) {
            if (valid && i != newest) {
                if (keys.pressed.getBoolean(direction[i])) {
                    keys.pressed.setBoolean(direction[i], false);
                    changed[i] = true;
                }
            } else if (changed[i]) {
                keys.pressed.setBoolean(direction[i], physical[i]);
                changed[i] = false;
            }
        }
    }

    void release() {
        release(false);
    }

    private void release(boolean returningToPlay) {
        if (mode == 0) return;
        for (int i = 0; i < direction.length; i++) {
            if (!changed[i] || direction[i] == null) continue;
            boolean preserve = false;
            try {
                // Hand a still-held direction back to the game when the player
                // closes inventory. Never create a fresh press on that transition.
                preserve = (mode == NULL_MOVE || returningToPlay)
                        && keys.screen.get(game) == null && keys.focus.getBoolean(game)
                        && keys.movement[i].get(options) == direction[i]
                        && keys.active() && keys.physical(direction[i])
                        && (Boolean) keys.alive.invoke(owner) && !(Boolean) keys.spectator.invoke(owner);
            } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
                // An uncertain key state cannot be handed off.
            }
            try {
                if (mode == INV_WALK && !preserve) keys.pressed.setBoolean(direction[i], false);
                if (mode == NULL_MOVE && preserve) keys.pressed.setBoolean(direction[i], true);
            } catch (IllegalAccessException | RuntimeException | LinkageError unavailable) {
                // Still release all other keys when a single binding is unavailable.
            }
        }
        Arrays.fill(direction, null);
        Arrays.fill(previous, false);
        Arrays.fill(changed, false);
        Arrays.fill(preferred, -1);
        mode = 0;
        game = owner = options = null;
    }

    private static final class Bindings {
        final Field screen, focus, pressed;
        final Field[] movement;
        final Method displayActive, physicalKey, keyCode, alive, spectator;
        final Class<?> inventory;

        Bindings(Class<?> mc, Class<?> player, Class<?> settings, Class<?> inventoryType, Class<?> displayType)
                throws ReflectiveOperationException {
            boolean obf = "ave".equals(mc.getName());
            screen = field(mc, obf ? "m" : "currentScreen");
            focus = field(mc, obf ? "r" : "inGameHasFocus");
            movement = new Field[] {
                    field(settings, obf ? "Y" : "keyBindForward"),
                    field(settings, obf ? "aa" : "keyBindBack"),
                    field(settings, obf ? "Z" : "keyBindLeft"),
                    field(settings, obf ? "ab" : "keyBindRight")
            };
            Class<?> key = movement[0].getType();
            for (Field f : movement) {
                if (f.getType() != key) throw new NoSuchFieldException("direction");
            }
            pressed = field(key, obf ? "h" : "pressed");
            physicalKey = method(settings, obf ? "a" : "isKeyDown", key);
            keyCode = method(key, obf ? "i" : "getKeyCode");
            alive = method(player, obf ? "ai" : "isEntityAlive");
            spectator = method(player, obf ? "v" : "isSpectator");
            ClassLoader loader = mc.getClassLoader();
            Class<?> display = displayType != null ? displayType : Class.forName("org.lwjgl.opengl.Display", false, loader);
            displayActive = method(display, "isActive");
            if (focus.getType() != boolean.class || pressed.getType() != boolean.class
                    || Modifier.isStatic(pressed.getModifiers()) || !Modifier.isStatic(physicalKey.getModifiers())
                    || !Modifier.isStatic(displayActive.getModifiers()) || keyCode.getReturnType() != int.class
                    || displayActive.getReturnType() != boolean.class || physicalKey.getReturnType() != boolean.class
                    || alive.getReturnType() != boolean.class || spectator.getReturnType() != boolean.class) {
                throw new NoSuchFieldException("movement input layout");
            }
            Class<?> personal = inventoryType;
            if (personal == null) {
                try {
                    personal = Class.forName(obf ? "azc" : "net.minecraft.client.gui.inventory.GuiInventory", false, loader);
                } catch (ClassNotFoundException | LinkageError absent) {
                    // Do not guess an inventory class by title or inheritance.
                }
            }
            inventory = personal != null && screen.getType().isAssignableFrom(personal) ? personal : null;
        }

        boolean active() throws ReflectiveOperationException {
            return (Boolean) displayActive.invoke(null);
        }

        boolean physical(Object key) throws ReflectiveOperationException {
            int code = (Integer) keyCode.invoke(key);
            // Menu mouse buttons and unbound controls cannot become movement.
            return code > 0 && code < 256 && (Boolean) physicalKey.invoke(null, key);
        }

        static Field field(Class<?> type, String name) throws NoSuchFieldException {
            Field field = type.getDeclaredField(name);
            field.setAccessible(true);
            return field;
        }

        static Method method(Class<?> type, String name, Class<?>... args) throws NoSuchMethodException {
            for (Class<?> current = type; current != null; current = current.getSuperclass()) {
                try {
                    Method method = current.getDeclaredMethod(name, args);
                    method.setAccessible(true);
                    return method;
                } catch (NoSuchMethodException absent) {
                    // Try this player's superclass.
                }
            }
            throw new NoSuchMethodException(name);
        }
    }
}
