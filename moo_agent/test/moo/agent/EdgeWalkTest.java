package moo.agent;

import java.util.Collections;
import java.util.List;

/** An isolated floor with a ledge at z=0 and a configurable lower slab. */
public final class EdgeWalkTest {
    static final class Box {
        final double bottom, minZ;
        Box(double x0, double y0, double z0, double x1, double y1, double z1) {
            bottom = y0;
            minZ = z0;
        }
    }
    static final class World {
        double floor = -1;
        boolean unavailable;
        List<Box> getCollisionBoxes(Box box) {
            if (unavailable) throw new IllegalStateException("changing floor");
            return box.minZ < 0 || box.bottom < floor
                    ? Collections.singletonList(box) : Collections.emptyList();
        }
    }
    static final class Game {
        boolean inGameHasFocus = true;
        Object currentScreen;
        World theWorld = new World();
    }
    static final class Key {
        boolean pressed, manual;
        boolean isKeyDown() { return pressed; }
    }
    static final class Settings {
        Key keyBindForward = new Key(), keyBindBack = new Key(), keyBindLeft = new Key();
        Key keyBindRight = new Key(), keyBindJump = new Key(), keyBindSneak = new Key();
        Key keyBindUseItem = new Key();
        static boolean isKeyDown(Key k) { return k.manual; }
    }
    static final class Capabilities { boolean isFlying; }
    static final class ItemBlock {}
    static final class Stack {
        int stackSize = 5;
        boolean unavailable;
        Object item;
        Object getItem() {
            if (unavailable) throw new IllegalStateException("changing stack");
            return item;
        }
    }
    static final class Player {
        Object ridingEntity;
        boolean onGround = true, inWater;
        double posX, posY, posZ = -.2;
        float rotationYaw;
        Capabilities capabilities = new Capabilities();
        Stack held = new Stack();
        Stack getHeldItem() { return held; }
        Box getEntityBoundingBox() { return null; }
        boolean isEntityAlive() { return true; }
        boolean isSpectator() { return false; }
        boolean isInWater() { return inWater; }
        boolean isInLava() { return false; }
    }

    public static void main(String[] args) {
        Game mc = new Game();
        Player player = new Player();
        Settings s = new Settings();
        Key key = s.keyBindSneak;
        EdgeWalk edge = new EdgeWalk(Game.class, Player.class, Settings.class, ItemBlock.class);
        check(edge.supported() == 48, "Missing edge controls");
        check(new EdgeWalk(Game.class, Player.class, Settings.class).supported() == 16,
                "Missing block class must only disable Bridge Assist");
        check(new EdgeWalk(Object.class, Object.class, Object.class).supported() == 0,
                "Unknown layout advertised support");

        s.keyBindForward.pressed = true;
        edge.tick(mc, player, s, 16);
        check(key.pressed, "Forward ledge");
        mc.theWorld.floor = -.5;
        edge.tick(mc, player, s, 16);
        check(!key.pressed, "A descending half-step is safe");
        mc.theWorld.floor = -2;
        player.rotationYaw = 90;
        edge.tick(mc, player, s, 16);
        check(!key.pressed, "Travel along a supported edge");
        s.keyBindLeft.pressed = true;
        s.keyBindForward.pressed = false;
        edge.tick(mc, player, s, 16);
        check(key.pressed, "Strafe towards the edge");
        s.keyBindJump.pressed = true;
        edge.tick(mc, player, s, 16);
        check(!key.pressed, "Manual jump interrupted");
        s.keyBindJump.pressed = false;
        player.onGround = false;
        edge.tick(mc, player, s, 16);
        check(!key.pressed, "Midair assistance");
        player.onGround = true;
        player.capabilities.isFlying = true;
        edge.tick(mc, player, s, 16);
        check(!key.pressed, "Flight assistance");
        player.capabilities.isFlying = false;
        s.keyBindUseItem.pressed = true;
        player.held.item = new ItemBlock();
        edge.tick(mc, player, s, 32);
        check(!key.pressed, "Bridge Assist without backing up");
        s.keyBindLeft.pressed = false;
        s.keyBindBack.pressed = true;
        player.rotationYaw = 180;
        player.held.item = new Object();
        edge.tick(mc, player, s, 32);
        check(!key.pressed, "Bridge Assist with a non-block");
        player.held.item = new ItemBlock();
        player.held.stackSize = 0;
        edge.tick(mc, player, s, 32);
        check(!key.pressed, "Bridge Assist with empty stack");
        player.held.stackSize = 2;
        s.keyBindUseItem.pressed = false;
        edge.tick(mc, player, s, 32);
        check(!key.pressed, "Bridge Assist without item use");
        s.keyBindUseItem.pressed = true;
        edge.tick(mc, player, s, 32);
        check(key.pressed, "Bridge Assist with a block");
        player.held.unavailable = true;
        edge.tick(mc, player, s, 32);
        check(!key.pressed && edge.supported() == 48, "A transient stack error disabled Bridge Assist");
        player.held.unavailable = false;
        edge.tick(mc, player, s, 32);
        check(key.pressed, "Failed to resume after a stack change");
        mc.theWorld.unavailable = true;
        edge.tick(mc, player, s, 32);
        check(!key.pressed && edge.supported() == 48, "A temporary collision error disabled both modules");
        mc.theWorld.unavailable = false;
        edge.tick(mc, player, s, 32);
        check(key.pressed, "Failed to resume after a collision error");
        key.pressed = false;
        edge.tick(mc, player, s, 32);
        edge.tick(mc, player, s, 32);
        check(!key.pressed, "External cancellation was immediately overridden");
        key.pressed = true;
        s.keyBindUseItem.pressed = false;
        edge.tick(mc, player, s, 32);
        check(key.pressed, "Cleared a toggle after relinquishing ownership");
        key.pressed = false;
        s.keyBindUseItem.pressed = true;
        edge.tick(mc, player, s, 32);
        check(key.pressed, "New approach did not rearm Bridge Assist");
        key.manual = true;
        edge.tick(mc, player, s, 32);
        key.manual = key.pressed = false;
        edge.tick(mc, player, s, 32);
        check(!key.pressed, "Pressing and releasing sneak was ignored");
        s.keyBindBack.pressed = false;
        edge.tick(mc, player, s, 32);
        s.keyBindBack.pressed = true;
        edge.tick(mc, player, s, 32);
        check(key.pressed, "Resuming movement did not rearm Bridge Assist");
        mc.currentScreen = new Object();
        edge.tick(mc, player, s, 32);
        check(!key.pressed, "Menu kept sneak held");
        mc.currentScreen = null;
        edge.tick(mc, player, s, 32);
        mc.inGameHasFocus = false;
        edge.tick(mc, player, s, 32);
        check(!key.pressed, "Focus loss kept sneak held");
        mc.inGameHasFocus = true;
        edge.tick(mc, player, s, 32);
        key.manual = true;
        edge.release();
        check(key.pressed, "A manual key press must take priority");
        key.manual = false;
        edge.tick(mc, player, s, 32);
        edge.release();
        check(key.pressed, "Stole an existing toggle-sneak press");
        key.pressed = false;
        edge.tick(mc, player, s, 32);
        edge.tick(mc, new Player(), new Settings(), 32);
        check(!key.pressed, "Changing the player kept a stale binding");
        edge.tick(mc, player, s, 32);
        edge.tick(mc, player, s, 0);
        check(!key.pressed, "Disabled module kept sneak held");
        configuredDirections();
        manualApproachAndRebind();
        System.out.println("Safe Walk and Bridge Assist tests passed");
    }

    private static void manualApproachAndRebind() {
        Game mc = new Game();
        Player player = new Player();
        Settings s = new Settings();
        EdgeWalk edge = new EdgeWalk(Game.class, Player.class, Settings.class, ItemBlock.class);
        Key key = s.keyBindSneak;
        s.keyBindForward.pressed = true;
        key.manual = key.pressed = true;
        edge.tick(mc, player, s, EdgeWalk.SAFE_WALK);
        key.manual = key.pressed = false;
        edge.tick(mc, player, s, EdgeWalk.SAFE_WALK);
        check(!key.pressed, "Reasserted sneak after releasing a pre-existing manual hold");
        s.keyBindForward.pressed = false;
        edge.tick(mc, player, s, EdgeWalk.SAFE_WALK);
        s.keyBindForward.pressed = true;
        edge.tick(mc, player, s, EdgeWalk.SAFE_WALK);
        check(key.pressed, "New approach did not rearm Safe Walk");
        s.keyBindLeft = null;
        edge.tick(mc, player, s, EdgeWalk.SAFE_WALK);
        check(!key.pressed && edge.supported() == 48, "Missing direction retired both bindings");
        s.keyBindLeft = new Key();
        s.keyBindForward.pressed = false;
        s.keyBindBack.pressed = true;
        player.rotationYaw = 180;
        player.held.item = new ItemBlock();
        s.keyBindUseItem = null;
        edge.tick(mc, player, s, EdgeWalk.BRIDGE_ASSIST);
        check(!key.pressed && edge.supported() == 48, "Missing use key retired Bridge Assist");
        s.keyBindUseItem = new Key();
        s.keyBindUseItem.pressed = true;
        edge.tick(mc, player, s, EdgeWalk.BRIDGE_ASSIST);
        check(key.pressed, "Did not follow the newly assigned use key");
        mc.theWorld = new World();
        mc.theWorld.floor = -.5;
        edge.tick(mc, player, s, EdgeWalk.BRIDGE_ASSIST);
        check(!key.pressed, "Kept previous world's sneak hold");
    }

    private static void configuredDirections() {
        EdgeWalk edge = new EdgeWalk(Game.class, Player.class, Settings.class, ItemBlock.class);
        Game mc = new Game();
        Player player = new Player();
        player.posZ = -.1;
        Settings s = new Settings();
        Key key = s.keyBindSneak;
        s.keyBindForward.pressed = true;
        edge.tick(mc, player, s, EdgeWalk.SAFE_WALK);
        check(key.pressed, "Expected ledge hold before settings change");
        edge.configure(ModuleOptions.parse(Collections.singletonMap("visual_safe_walk_forward", "0")));
        edge.tick(mc, player, s, EdgeWalk.SAFE_WALK);
        check(!key.pressed, "Disabling forward protection kept the key held");
        s.keyBindForward.pressed = false;
        s.keyBindLeft.pressed = true;
        player.rotationYaw = 90;
        edge.tick(mc, player, s, EdgeWalk.SAFE_WALK);
        check(key.pressed, "Forward option disabled lateral movement");
        edge.configure(ModuleOptions.parse(Collections.singletonMap("visual_safe_walk_strafe", "0")));
        edge.tick(mc, player, s, EdgeWalk.SAFE_WALK);
        check(!key.pressed, "Sideways protection ignored its filter");
        player.rotationYaw = 180;
        s.keyBindBack.pressed = true;
        edge.tick(mc, player, s, EdgeWalk.SAFE_WALK);
        check(key.pressed, "A backward diagonal should use the backward option");
        edge.configure(ModuleOptions.parse(Collections.singletonMap("visual_safe_walk_backward", "0")));
        edge.tick(mc, player, s, EdgeWalk.SAFE_WALK);
        check(!key.pressed, "Backward protection ignored its filter");
        s.keyBindUseItem.pressed = true;
        player.held.item = new ItemBlock();
        edge.tick(mc, player, s, EdgeWalk.BRIDGE_ASSIST | EdgeWalk.SAFE_WALK);
        check(key.pressed, "Safe Walk unexpectedly blocked Bridge Assist");
        edge.configure(ModuleOptions.parse(Collections.singletonMap("visual_bridge_assist_diagonal", "0")));
        edge.tick(mc, player, s, EdgeWalk.BRIDGE_ASSIST);
        check(!key.pressed, "Bridge Assist ignored the diagonal restriction");
        s.keyBindLeft.pressed = false;
        edge.tick(mc, player, s, EdgeWalk.BRIDGE_ASSIST);
        check(key.pressed, "Straight backward movement was also blocked");
        edge.release();
        check(!key.pressed, "Configured Bridge Assist did not release");
    }

    private static void check(boolean ok, String error) {
        if (!ok) throw new AssertionError(error);
    }
}
