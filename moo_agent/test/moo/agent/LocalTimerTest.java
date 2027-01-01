package moo.agent;

import java.util.function.Consumer;

/** Fixture clocks only. No launcher, game session, input or network needed. */
public final class LocalTimerTest {
    public static void main(String[] args) throws Exception {
        check(!new LocalTimer(Object.class).supported(), "unknown layout");
        if (args.length == 1 && args[0].equals("--vanilla")) {
            Class<?> client = Class.forName("ave", false, LocalTimerTest.class.getClassLoader());
            check(new LocalTimer(client).supported(), "vanilla clock mapping");
        }
        Game game = new Game();
        LocalTimer adapter = new LocalTimer(Game.class);
        check(adapter.supported(), "fixture unavailable");
        adapter.tick(game, game.theWorld, true, 100);
        check(game.timer.timerSpeed == 1f, "default speed");
        adapter.tick(game, game.theWorld, true, 25);
        check(game.timer.timerSpeed == .25f, "minimum speed");
        adapter.tick(game, game.theWorld, true, 200);
        check(game.timer.timerSpeed == 2f, "maximum speed");
        adapter.tick(game, game.theWorld, true, 100);
        check(game.timer.timerSpeed == 1f, "return to normal");
        for (int invalid : new int[]{-1, 0, 24, 201, Integer.MAX_VALUE}) {
            adapter.tick(game, game.theWorld, true, 175);
            adapter.tick(game, game.theWorld, true, invalid);
            check(game.timer.timerSpeed == 1f, "invalid configuration");
        }
        adapter.tick(game, game.theWorld, true, 75);
        adapter.tick(game, game.theWorld, false, 75);
        check(game.timer.timerSpeed == 1f, "disable");
        adapter.tick(game, game.theWorld, true, 75);
        adapter.release();
        adapter.release();
        check(game.timer.timerSpeed == 1f, "release");

        blocked(g -> g.single = false);
        blocked(g -> g.server = null);
        blocked(g -> g.server.open = true);
        blocked(g -> g.server.unavailable = true);
        blocked(g -> g.currentScreen = new Object());
        blocked(g -> g.inGameHasFocus = false);
        blocked(g -> g.paused = true);
        blocked(g -> g.theWorld = null);
        blocked(g -> g.thePlayer = null);
        transitions();
        externalOwner();
        System.out.println("LocalTimer private world, pause, bounds and ownership tests passed");
    }

    private static void blocked(Consumer<Game> interrupt) {
        Game game = new Game();
        LocalTimer timer = new LocalTimer(Game.class);
        timer.tick(game, game.theWorld, true, 125);
        check(game.timer.timerSpeed == 1.25f, "initial application");
        interrupt.accept(game);
        timer.tick(game, game.theWorld, true, 150);
        check(game.timer.timerSpeed == 1f, "retained old speed after interruption");
        timer.tick(game, game.theWorld, true, 150);
        check(game.timer.timerSpeed == 1f, "reapplied outside private gameplay");
        game.timer.timerSpeed = .9f;
        timer.tick(game, game.theWorld, true, 150);
        timer.release();
        check(game.timer.timerSpeed == .9f, "changed an unrelated speed");
    }

    private static void transitions() {
        Game game = new Game();
        LocalTimer timer = new LocalTimer(Game.class);
        Object old = game.theWorld;
        timer.tick(game, old, true, 60);
        game.theWorld = new Object();
        timer.tick(game, game.theWorld, true, 60);
        check(game.timer.timerSpeed == 1f, "carried speed into another world");
        timer.tick(game, old, true, 60);
        check(game.timer.timerSpeed == 1f, "stale world");
        timer.tick(game, game.theWorld, true, 60);
        game.server = new Server();
        timer.tick(game, game.theWorld, true, 60);
        check(game.timer.timerSpeed == 1f, "new integrated session");
        timer.tick(game, game.theWorld, true, 60);
        game.thePlayer = new Object();
        timer.tick(game, game.theWorld, true, 60);
        check(game.timer.timerSpeed == 1f, "carried speed across player replacement");
        timer.tick(game, game.theWorld, true, 60);
        Clock previous = game.timer;
        game.timer = new Clock();
        timer.tick(game, game.theWorld, true, 60);
        check(previous.timerSpeed == 1f && game.timer.timerSpeed == 1f, "replaced clock");
        timer.tick(game, game.theWorld, true, 60);
        timer.tick(null, null, true, 60);
        check(game.timer.timerSpeed == 1f, "game closed");
    }

    private static void externalOwner() {
        Game game = new Game();
        LocalTimer timer = new LocalTimer(Game.class);
        game.timer.timerSpeed = 1.2f;
        timer.tick(game, game.theWorld, true, 120);
        timer.release();
        check(game.timer.timerSpeed == 1.2f, "adopted existing speed");
        game.timer.timerSpeed = 1f;
        timer.tick(game, game.theWorld, true, 140);
        game.timer.timerSpeed = .7f;
        timer.tick(game, game.theWorld, true, 160);
        check(game.timer.timerSpeed == .7f, "overrode external change");
        game.timer.timerSpeed = 1f;
        timer.tick(game, game.theWorld, true, 160);
        check(game.timer.timerSpeed == 1f, "contested the same activation");
        timer.release();
        timer.tick(game, game.theWorld, true, 140);
        game.timer.timerSpeed = .8f;
        timer.release();
        check(game.timer.timerSpeed == .8f, "overrode external change during release");
    }

    private static void check(boolean ok, String message) {
        if (!ok) throw new AssertionError(message);
    }

    static final class Game {
        private Clock timer = new Clock();
        Object theWorld = new Object(), thePlayer = new Object(), currentScreen;
        boolean single = true, inGameHasFocus = true, paused;
        Server server = new Server();
        boolean isSingleplayer() { return single; }
        boolean isGamePaused() { return paused; }
        Server getIntegratedServer() { return server; }
    }

    static final class Server {
        boolean open, unavailable;
        boolean getPublic() {
            if (unavailable) throw new IllegalStateException("state unavailable");
            return open;
        }
    }

    static final class Clock { float timerSpeed = 1f; }
}
