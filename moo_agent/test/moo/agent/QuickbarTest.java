package moo.agent;

import java.util.Arrays;
import java.util.HashMap;
import java.util.Map;

public final class QuickbarTest {
    public static void main(String[] args) {
        Game game = new Game();
        Player player = new Player();
        Quickbar bar = new Quickbar(Game.class, Player.class, Sword.class);
        check(bar.supported() == 12, "Expected both selection features");
        check(new Quickbar(Object.class, Player.class, Sword.class).supported() == 8, "Sword-only fallback");
        check(new Quickbar(Game.class, Object.class).supported() == 0, "Unsupported layout");
        Inventory inv = player.inventory;
        Stack[] slots = inv.mainInventory;
        slots[0] = new Stack(new Item(), 1, false);
        slots[1] = new Stack(new Item(), 3, true);
        slots[2] = new Stack(new Item(), 7, true);
        slots[3] = new Stack(new Item(), 9, false);
        slots[4] = new Stack(new Sword(2), 15, true);
        slots[5] = new Stack(new Sword(3), 15, true);
        slots[6] = new Stack(new Item(), 18, true);
        slots[6].damage = 99;
        slots[7] = new Stack(new Item(), 12, true);
        slots[7].stackSize = 0;
        slots[9] = new Stack(new Item(), 30, true);
        Stack[] original = slots.clone();

        bar.tick(game, player, 12, false, true, false);
        check(inv.currentItem == 0, "Switched without attack input");
        bar.tick(game, player, 12, true, true, false);
        check(inv.currentItem == 2, "Did not choose the best usable harvesting tool");
        game.theWorld.state.block.material.free = true;
        bar.tick(game, player, 12, true, true, false);
        check(inv.currentItem == 3, "Did not adapt to a new block");
        bar.tick(game, player, 12, true, false, false);
        check(inv.currentItem == 0, "Failed to restore slot when mining ended");

        bar.tick(game, player, 12, true, false, true);
        check(inv.currentItem == 5, "Missing sword selection");
        bar.tick(game, player, 12, true, false, false);
        check(inv.currentItem == 5, "Brief miss caused repeated swapping");
        inv.currentItem = 4;
        bar.tick(game, player, 12, true, true, false);
        bar.tick(game, player, 12, true, false, true);
        bar.release();
        check(inv.currentItem == 4, "Overrode a manual selection");
        bar.tick(game, player, 8, true, false, true);
        check(inv.currentItem == 4, "Replaced a manually held sword");
        bar.release();

        inv.currentItem = 0;
        bar.tick(game, player, 8, true, true, false);
        check(inv.currentItem == 0, "Weapon mode selected a tool");
        bar.tick(game, player, 8, true, false, true);
        bar.tick(game, player, 8, false, false, false);
        check(inv.currentItem == 0, "Releasing attack failed to restore the slot");
        bar.tick(game, player, 4, true, true, false);
        bar.tick(game, player, 0, true, true, false);
        check(inv.currentItem == 0, "Disabling did not restore the original slot");
        bar.tick(game, player, 4, true, true, false);
        inv.currentItem = 1;
        bar.release();
        check(inv.currentItem == 1, "Reverted a last-moment manual selection");
        bar.tick(game, player, 4, true, true, false);
        bar.tick(game, new Player(), 4, true, true, false);
        check(inv.currentItem == 1, "Switching player left the old selection behind");
        check(Arrays.equals(original, slots), "Inventory contents changed");
        changingBlockAndStack();
        configuredSelection();
        System.out.println("Quickbar selection, manual priority and restore tests passed");
    }

    private static void configuredSelection() {
        Game game = new Game();
        Player player = new Player();
        Quickbar bar = new Quickbar(Game.class, Player.class, Sword.class);
        int both = Quickbar.AUTO_TOOL | Quickbar.AUTO_WEAPON;
        Inventory inv = player.inventory;
        Stack[] slots = inv.mainInventory;
        slots[1] = new Stack(new Item(), 7, true);
        slots[1].damage = 95;
        slots[2] = new Stack(new Item(), 4, true);
        slots[2].damage = 91;
        slots[3] = new Stack(new Item(), 2, true);
        slots[3].damage = 100;
        slots[3].damageable = false;
        slots[4] = new Stack(new Sword(6), 1, false);
        slots[4].damage = 94;
        slots[5] = new Stack(new Sword(2), 1, false);
        slots[5].damage = 90;
        Map<String, String> values = new HashMap<>();
        values.put("visual_auto_tool_min_durability", "9");
        values.put("visual_auto_tool_restore", "0");
        bar.configure(ModuleOptions.parse(values));
        bar.tick(game, player, both, true, true, false);
        check(inv.currentItem == 2, "Tool durability threshold should be inclusive");
        bar.tick(game, player, both, true, false, false);
        bar.tick(game, player, both, false, false, false);
        check(inv.currentItem == 2, "Restore off did not keep the chosen tool");
        bar.tick(game, player, both, true, false, true);
        check(inv.currentItem == 4, "Tool durability affected sword selection");
        bar.tick(game, player, both, false, false, false);
        check(inv.currentItem == 2, "Tool restore setting affected the sword");

        values.put("visual_auto_weapon_min_durability", "10");
        values.put("visual_auto_weapon_restore", "0");
        values.put("visual_auto_tool_min_durability", "100");
        bar.configure(ModuleOptions.parse(values));
        bar.tick(game, player, both, true, false, true);
        check(inv.currentItem == 5, "Sword durability threshold ignored");
        bar.tick(game, player, both, false, false, false);
        check(inv.currentItem == 5, "Restore off did not keep the chosen sword");
        bar.tick(game, player, both, true, true, false);
        check(inv.currentItem == 3, "Excluded a non-degrading tool");
        bar.tick(game, player, 0, false, false, false);
        check(inv.currentItem == 5, "Disabled feature kept its temporary selection");
        inv.currentItem = 0;
        bar.tick(game, player, both, true, false, true);
        bar.release();
        check(inv.currentItem == 0, "World release kept the temporary sword");
        bar.tick(game, player, both, true, true, false);
        inv.currentItem = 6;
        bar.tick(game, player, both, true, false, true);
        bar.release();
        check(inv.currentItem == 6, "Durability or restore settings overrode a manual change");
        bar.configure(ModuleOptions.defaults());
        bar.tick(game, player, both, true, true, false);
        check(inv.currentItem == 1, "Tool did not return to its default threshold");
        bar.tick(game, player, both, false, false, false);
        check(inv.currentItem == 6, "Default restore did not return");
    }

    private static void changingBlockAndStack() {
        Game game = new Game();
        Player player = new Player();
        Quickbar bar = new Quickbar(Game.class, Player.class, Sword.class);
        Inventory inv = player.inventory;
        Stack[] slots = inv.mainInventory;
        slots[0] = new Stack(new Item(), 1, false);
        slots[1] = new Stack(new Item(), 1, true);
        slots[2] = new Stack(new Item(), 4, true);
        slots[2].unavailable = true;
        bar.tick(game, player, 12, true, true, false);
        check(inv.currentItem == 1 && bar.supported() == 12,
                "A harvestable tool with hand speed should beat an unharvestable item");
        game.theWorld.state.block.material.free = true;
        bar.tick(game, player, 12, true, true, false);
        check(inv.currentItem == 0, "Unnecessary selection on a block that accepts bare hands");
        slots[2].unavailable = false;
        bar.tick(game, player, 12, true, true, false);
        check(inv.currentItem == 2, "A formerly unreadable stack was ignored");
        game.theWorld.unavailable = true;
        bar.tick(game, player, 12, true, true, false);
        check(inv.currentItem == 0 && bar.supported() == 12, "Temporary target change disabled Auto Tool");
        game.theWorld.unavailable = false;
        bar.tick(game, player, 12, true, true, false);
        check(inv.currentItem == 2, "Did not resume after the target changed");
        game.theWorld.unavailable = true;
        bar.tick(game, player, 12, true, true, false);
        inv.currentItem = 1;
        game.theWorld.unavailable = false;
        bar.tick(game, player, 12, true, true, false);
        bar.release();
        check(inv.currentItem == 1, "Lost a manual switch during a target change");
        inv.currentItem = 0;
        game.theWorld.onRead = () -> inv.currentItem = 1;
        bar.tick(game, player, 12, true, true, false);
        bar.release();
        check(inv.currentItem == 1, "Overwrote an external switch during block lookup");
    }

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }

    public static final class Game {
        public final World theWorld = new World();
        public final Hit objectMouseOver = new Hit();
    }
    public static final class Player { public final Inventory inventory = new Inventory(); }
    public static final class Inventory {
        public int currentItem;
        public final Stack[] mainInventory = new Stack[36];
    }
    public static final class World {
        final State state = new State();
        boolean unavailable;
        Runnable onRead;
        public State getBlockState(Pos pos) {
            if (unavailable) throw new IllegalStateException("changing block");
            if (onRead != null) onRead.run();
            return state;
        }
    }
    public static final class Pos {}
    public static final class Hit { public Pos getBlockPos() { return new Pos(); } }
    public static final class State {
        final Block block = new Block();
        public Block getBlock() { return block; }
    }
    public static final class Block {
        final Material material = new Material();
        public Material getMaterial() { return material; }
    }
    public static final class Material {
        boolean free;
        public boolean isToolNotRequired() { return free; }
    }
    public static class Item {}
    public static final class Sword extends Item {
        final float power;
        Sword(float power) { this.power = power; }
        public float getDamageVsEntity() { return power; }
    }
    public static final class Stack {
        final Item item;
        final float speed;
        final boolean harvest;
        boolean unavailable, damageable = true;
        public int stackSize = 1, damage;
        Stack(Item item, float speed, boolean harvest) {
            this.item = item;
            this.speed = speed;
            this.harvest = harvest;
        }
        public Item getItem() {
            if (unavailable) throw new IllegalStateException("changing stack");
            return item;
        }
        public boolean isItemStackDamageable() { return damageable; }
        public int getItemDamage() { return damage; }
        public int getMaxDamage() { return 100; }
        public float getStrVsBlock(Block block) { return speed; }
        public boolean canHarvestBlock(Block block) { return harvest; }
    }
}
