package moo.agent;

public final class LocalDelaysTest {
    enum Action { NONE, BOW, EAT, DRINK }
    static class Item {}
    static final class Block extends Item {}
    static final class Stack {
        Item held = new Item();
        Action use = Action.NONE;
        int stackSize = 1;
        boolean itemUnavailable, actionUnavailable;
        public Item getItem() {
            if (itemUnavailable) throw new IllegalStateException("changing stack");
            return held;
        }
        public Action getItemUseAction() {
            if (actionUnavailable) throw new IllegalStateException("changing action");
            return use;
        }
    }
    static final class Player {
        Stack stack = new Stack();
        public Stack getHeldItem() { return stack; }
    }
    static final class Game {
        private int leftClickCounter = 10000, rightClickDelayTimer = 4;
        private Controller playerController = new Controller();
    }
    static final class Controller { private int blockHitDelay = 5; }

    public static void main(String[] args) {
        LocalDelays delays = new LocalDelays(Game.class, Player.class, Block.class);
        int all = 0x7800;
        check(delays.supported() == all);
        check(new LocalDelays(Object.class, Object.class).supported() == 0);
        Game game = new Game();
        Player player = new Player();
        delays.tick(game, player, all, true, false, false);
        check(game.leftClickCounter == 10000 && game.rightClickDelayTimer == 4);
        game.leftClickCounter = 10;
        delays.tick(game, player, 0, true, true, false);
        check(game.leftClickCounter == 10 && game.playerController.blockHitDelay == 5);
        delays.tick(game, player, all, false, true, false);
        check(game.playerController.blockHitDelay == 5);
        delays.tick(game, player, all, true, true, false);
        check(game.leftClickCounter == 10 && game.playerController.blockHitDelay == 1);
        player.stack.held = new Block();
        delays.tick(game, player, all, true, false, false);
        check(game.leftClickCounter == 0 && game.rightClickDelayTimer == 1);
        player.stack.held = new Item();
        for (Action action : Action.values()) {
            game.rightClickDelayTimer = 4;
            player.stack.use = action;
            delays.tick(game, player, all, false, false, true);
            check(game.rightClickDelayTimer == 4);
            delays.tick(game, player, all, false, false, false);
            check(game.rightClickDelayTimer == (action == Action.EAT || action == Action.DRINK ? 0 : 4));
        }
        game.rightClickDelayTimer = 4;
        player.stack.use = Action.EAT;
        player.stack.actionUnavailable = true;
        delays.tick(game, player, all, false, false, false);
        check(delays.supported() == all && game.rightClickDelayTimer == 4);
        player.stack.held = new Block();
        player.stack.stackSize = 0;
        delays.tick(game, player, all, false, false, false);
        check(game.rightClickDelayTimer == 4);
        player.stack.stackSize = 1;
        delays.tick(game, player, all, false, false, false);
        check(game.rightClickDelayTimer == 1);
        game.rightClickDelayTimer = 4;
        player.stack.itemUnavailable = true;
        delays.tick(game, player, all, false, false, false);
        check(delays.supported() == all && game.rightClickDelayTimer == 4);
        player.stack.held = new Item();
        player.stack.actionUnavailable = player.stack.itemUnavailable = false;
        delays.tick(game, player, all, false, false, false);
        check(game.rightClickDelayTimer == 0);
        game.rightClickDelayTimer = 5;
        delays.tick(game, player, all, false, false, false);
        check(game.rightClickDelayTimer == 5);
        checkCustomLimits();
        checkLiveUpdate();
        System.out.println("Local delays passed");
    }

    private static void checkCustomLimits() {
        LocalDelays delays = new LocalDelays(Game.class, Player.class, Block.class);
        Game game = new Game();
        Player player = new Player();
        int all = delays.supported();
        AgentSettings custom = AgentSettings.parse("{\"visual_fast_place_ticks\":3,\"visual_fast_mine_ticks\":4,"
                + "\"visual_no_hit_delay_ticks\":6,\"visual_no_use_delay_ticks\":2}", (long) all << 4);
        delays.configure(custom.delays);
        for (int original = -1; original <= 11; original++) {
            game.leftClickCounter = original;
            game.rightClickDelayTimer = original;
            player.stack.held = new Block();
            delays.tick(game, player, all, true, false, false);
            check(game.leftClickCounter == (original <= 10 ? Math.min(original, 6) : original));
            check(game.rightClickDelayTimer == (original <= 4 ? Math.min(original, 3) : original));
            game.playerController.blockHitDelay = original;
            delays.tick(game, player, all, true, true, false);
            check(game.playerController.blockHitDelay == (original <= 5 ? Math.min(original, 4) : original));
            player.stack.held = new Item();
            player.stack.use = Action.DRINK;
            game.rightClickDelayTimer = original;
            delays.tick(game, player, all, false, false, false);
            check(game.rightClickDelayTimer == (original <= 4 ? Math.min(original, 2) : original));
        }
        delays.configure(null);
        game.leftClickCounter = 10;
        game.rightClickDelayTimer = 4;
        delays.tick(game, player, all, true, false, false);
        check(delays.supported() == all && game.leftClickCounter == 0 && game.rightClickDelayTimer == 0);
    }

    private static void checkLiveUpdate() {
        Game game = new Game();
        Player player = new Player();
        Object options = new Object(), world = new Object();
        LocalModules modules = new LocalModules(Game.class, Player.class, Object.class, (ctx, frame) -> 0);
        int mask = LocalDelays.MISS | LocalDelays.USE;
        long permissions = (long) mask << 4;
        player.stack.use = Action.EAT;
        game.leftClickCounter = 10;
        AgentSettings normal = AgentSettings.parse("{\"visual_no_hit_delay_ticks\":10,"
                + "\"visual_no_use_delay_ticks\":4}", permissions);
        modules.configureTiming(normal);
        modules.tick(0, 0, game, world, player, options, null, null, normal.modules,
                true, true, false, false, 1000, 100, 0, false);
        check(game.leftClickCounter == 10 && game.rightClickDelayTimer == 4);
        AgentSettings custom = AgentSettings.parse("{\"visual_no_hit_delay_ticks\":7,"
                + "\"visual_no_use_delay_ticks\":3}", permissions);
        modules.configureTiming(custom);
        modules.tick(0, 50, game, world, player, options, null, null, custom.modules,
                true, true, false, false, 1000, 100, 0, false);
        check(game.leftClickCounter == 7 && game.rightClickDelayTimer == 3);
        modules.configureTiming(AgentSettings.disabled());
        modules.tick(0, 100, game, world, player, options, null, null, 0,
                true, true, false, false, 1000, 100, 0, false);
        check(game.leftClickCounter == 7 && game.rightClickDelayTimer == 3);
    }

    private static void check(boolean result) {
        if (!result) throw new AssertionError("Unexpected local cooldown");
    }
}
