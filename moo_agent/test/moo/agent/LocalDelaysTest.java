package moo.agent;

public final class LocalDelaysTest {
    enum Action { NONE, BOW, EAT, DRINK }
    static class Item {}
    static final class Block extends Item {}
    static final class Stack {
        Item held = new Item();
        Action use = Action.NONE;
        public Item getItem() { return held; }
        public Action getItemUseAction() { return use; }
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
        System.out.println("Local delays passed");
    }

    private static void check(boolean result) {
        if (!result) throw new AssertionError("Unexpected local cooldown");
    }
}
