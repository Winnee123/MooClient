package moo.agent;

import java.util.Collections;

/** Independent keyboard and screen fixtures. No native display required. */
public final class InventoryWalkTest {
    static final class Window {
        static boolean focused = true;
        static boolean unavailable;
        static boolean isActive() {
            if (unavailable) throw new IllegalStateException("window is being recreated");
            return focused;
        }
    }
    static class Inventory {}
    static final class Search extends Inventory {}
    static final class Game {
        Object currentScreen;
        boolean inGameHasFocus;
    }
    static final class Player {
        boolean spectator;
        boolean isEntityAlive() { return true; }
        boolean isSpectator() { return spectator; }
    }
    static final class Key {
        boolean manual, pressed;
        int code;
        Key(int code) { this.code = code; }
        int getKeyCode() { return code; }
        void input(boolean down) { manual = pressed = down; }
    }
    static final class Settings {
        Key keyBindForward = new Key(17), keyBindBack = new Key(31);
        Key keyBindLeft = new Key(30), keyBindRight = new Key(32);
        static boolean isKeyDown(Key k) { return k.manual; }
    }

    public static void main(String[] args) {
        final int inventory = InventoryWalk.INV_WALK, opposite = InventoryWalk.NULL_MOVE;
        InventoryWalk control = new InventoryWalk(Game.class, Player.class, Settings.class,
                Inventory.class, Window.class);
        Game game = new Game();
        Settings settings = new Settings();
        Player player = new Player();
        Key forward = settings.keyBindForward, back = settings.keyBindBack;
        Key left = settings.keyBindLeft, right = settings.keyBindRight;
        check(control.supported() == (inventory | opposite), "Missing controls");
        check(new InventoryWalk(Object.class, Object.class, Object.class).supported() == 0,
                "Unknown game reported controls");
        game.currentScreen = new Inventory();
        forward.code = 57; // Remapped key.
        forward.manual = true;
        right.manual = true;
        right.code = -99; // Mouse control must stay a menu click.
        control.tick(game, player, settings, game.currentScreen, inventory);
        check(forward.pressed && !right.pressed, "Remapped input or mouse isolation");
        forward.manual = false;
        control.tick(game, player, settings, game.currentScreen, inventory);
        check(!forward.pressed, "Movement after releasing the key");
        forward.manual = true;
        control.tick(game, player, settings, game.currentScreen, inventory);
        game.currentScreen = new Search();
        control.tick(game, player, settings, game.currentScreen, inventory);
        check(!forward.pressed, "Inventory subclass admitted");
        game.currentScreen = new Object();
        control.tick(game, player, settings, game.currentScreen, inventory);
        check(!forward.pressed, "Movement in chat or another container");
        game.currentScreen = new Inventory();
        control.tick(game, player, settings, game.currentScreen, inventory);
        Window.focused = false;
        control.tick(game, player, settings, game.currentScreen, inventory);
        check(!forward.pressed, "Window focus loss left movement held");
        Window.focused = true;
        control.tick(game, player, settings, game.currentScreen, inventory);
        Window.unavailable = true;
        control.tick(game, player, settings, game.currentScreen, inventory);
        check(!forward.pressed && control.supported() == (inventory | opposite),
                "A transient window error left a movement key held or disabled both controls");
        Window.unavailable = false;
        control.tick(game, player, settings, game.currentScreen, inventory);
        check(forward.pressed, "Inventory movement did not recover after the window returned");
        control.release();
        check(!forward.pressed, "Disabled inventory module left movement held");
        forward.input(true);
        control.tick(game, player, settings, game.currentScreen, inventory);
        control.release();
        check(forward.pressed, "Pre-existing input was released");
        forward.input(false);

        forward.manual = true;
        control.tick(game, player, settings, game.currentScreen, inventory);
        check(forward.pressed, "No movement before closing inventory");
        game.currentScreen = null;
        game.inGameHasFocus = true;
        control.tick(game, player, settings, null, inventory);
        check(forward.pressed, "Closing inventory cancelled a held direction");
        forward.input(false);
        game.currentScreen = new Inventory();
        forward.manual = true;
        control.tick(game, player, settings, game.currentScreen, inventory);
        Window.focused = false;
        game.currentScreen = null;
        control.tick(game, player, settings, null, inventory);
        check(!forward.pressed, "Handed off movement to an unfocused game");
        Window.focused = true;
        forward.input(false);
        right.code = 32;
        right.input(false);
        left.input(true);
        control.tick(game, player, settings, null, opposite);
        right.input(true);
        control.tick(game, player, settings, null, opposite);
        check(!left.pressed && right.pressed, "Newest side key missing");
        right.input(false);
        control.tick(game, player, settings, null, opposite);
        check(left.pressed && !right.pressed, "Original side key did not resume");
        forward.input(true);
        control.tick(game, player, settings, null, opposite);
        back.input(true);
        control.tick(game, player, settings, null, opposite);
        check(!forward.pressed && back.pressed && left.pressed, "Axis handling");
        control.tick(game, player, settings, null, 0);
        check(forward.pressed && back.pressed, "Disabling lost manual input");
        control.tick(game, player, settings, null, opposite);
        check(forward.pressed && back.pressed, "Guessed simultaneous key order");
        back.input(false);
        control.tick(game, player, settings, null, opposite);
        back.input(true);
        control.tick(game, player, settings, null, opposite);
        check(!forward.pressed, "Forward suppression not active");
        game.inGameHasFocus = false;
        game.currentScreen = new Object();
        control.tick(game, player, settings, game.currentScreen, inventory | opposite);
        check(!forward.pressed, "Synthesized movement on menu transition");
        configureAxes();
        System.out.println("Inventory screen selection, physical input and opposite key tests passed");
    }

    private static void configureAxes() {
        InventoryWalk control = new InventoryWalk(Game.class, Player.class, Settings.class,
                Inventory.class, Window.class);
        Game game = new Game();
        Player player = new Player();
        Settings settings = new Settings();
        Key forward = settings.keyBindForward, back = settings.keyBindBack;
        Key left = settings.keyBindLeft, right = settings.keyBindRight;
        game.currentScreen = new Inventory();
        forward.manual = left.manual = true;
        control.configure(ModuleOptions.parse(Collections.singletonMap("visual_inv_walk_forward_back", "0")));
        control.tick(game, player, settings, game.currentScreen, InventoryWalk.INV_WALK);
        check(!forward.pressed && left.pressed, "Forward inventory axis restriction");
        control.configure(ModuleOptions.parse(Collections.singletonMap("visual_inv_walk_strafe", "0")));
        control.tick(game, player, settings, game.currentScreen, InventoryWalk.INV_WALK);
        check(forward.pressed && !left.pressed, "Inventory axis change left a held direction");
        left.input(true);
        control.tick(game, player, settings, game.currentScreen, InventoryWalk.INV_WALK);
        control.release();
        check(!forward.pressed && left.pressed, "Configured inventory controls stole manual input");

        game.currentScreen = null;
        game.inGameHasFocus = true;
        forward.input(true);
        control.configure(ModuleOptions.parse(Collections.singletonMap("visual_null_move_forward_back", "0")));
        control.tick(game, player, settings, null, InventoryWalk.NULL_MOVE);
        right.input(true);
        back.input(true);
        control.tick(game, player, settings, null, InventoryWalk.NULL_MOVE);
        check(forward.pressed && back.pressed && !left.pressed && right.pressed,
                "Forward pair should remain manual when disabled");
        control.configure(ModuleOptions.parse(Collections.singletonMap("visual_null_move_strafe", "0")));
        control.tick(game, player, settings, null, InventoryWalk.NULL_MOVE);
        check(left.pressed && right.pressed, "Disabled lateral axis did not restore real input");
        back.input(false);
        control.tick(game, player, settings, null, InventoryWalk.NULL_MOVE);
        back.input(true);
        control.tick(game, player, settings, null, InventoryWalk.NULL_MOVE);
        check(!forward.pressed && back.pressed && left.pressed && right.pressed,
                "Lateral restriction affected the other axis");
        control.release();
        check(forward.pressed && back.pressed, "Configured Null Move did not release");
    }

    private static void check(boolean ok, String message) {
        if (!ok) throw new AssertionError(message);
    }
}
